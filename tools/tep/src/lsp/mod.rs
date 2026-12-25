//! Stdio JSON-RPC. Every edit publishes diagnostics for its own immutable,
//! in-memory version. Package and workspace checks read local paths without
//! writing lockfiles or building.
mod actions;
mod document;
mod features;
mod index;
use super::*;
use document::Document;
use index::CheckedUnit;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, Read, Write},
};

fn read_message(input: &mut impl BufRead) -> Result<Option<Value>> {
    let mut size = None;
    let mut remaining = 8192;
    loop {
        let mut line = String::new();
        let n = input.by_ref().take(remaining).read_line(&mut line)?;
        if n == 0 && remaining == 8192 {
            return Ok(None);
        }
        anyhow::ensure!(
            n > 0 && line.ends_with('\n'),
            "incomplete or oversized LSP header"
        );
        remaining -= n as u64;
        if line.trim().is_empty() {
            break;
        }
        let (key, value) = line.split_once(':').context("invalid LSP header")?;
        if key.eq_ignore_ascii_case("Content-Length") {
            anyhow::ensure!(size.is_none(), "duplicate Content-Length");
            size = Some(value.trim().parse::<usize>()?);
        }
    }
    let n = size.context("missing Content-Length")?;
    anyhow::ensure!(n <= 16 * 1024 * 1024, "LSP message exceeds 16 MiB");
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    Ok(Some(serde_json::from_slice(&bytes)?))
}
fn send(output: &mut impl Write, payload: Value) -> Result<()> {
    let body = serde_json::to_vec(&payload)?;
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(&body)?;
    output.flush()?;
    Ok(())
}

pub fn serve() -> Result<i32> {
    interactive::enable();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut documents = BTreeMap::<String, Document>::new();
    let mut units = Vec::<CheckedUnit>::new();
    let mut folders = BTreeSet::new();
    let mut versioned_edits = false;
    let mut started = false;
    let mut stopped = false;
    while let Some(message) = read_message(&mut input)? {
        let Some(method) = message["method"].as_str() else {
            continue;
        };
        let params = &message["params"];
        let header = &params["textDocument"];
        let uri = header["uri"].as_str().unwrap_or_default();
        if method == "exit" {
            return Ok(i32::from(!stopped));
        }
        let Some(id) = message.get("id") else {
            if !started || stopped {
                continue;
            }
            let mut invalidate_all = false;
            let mut publication = json!({"uri":uri,"diagnostics":[]});
            match method {
                "workspace/didChangeWatchedFiles" => invalidate_all = true,
                "workspace/didChangeWorkspaceFolders" => {
                    for dir in folder_paths(&params["event"]["removed"]) {
                        folders.remove(&dir);
                    }
                    folders.extend(folder_paths(&params["event"]["added"]));
                    invalidate_all = true;
                }
                _ if uri.is_empty() => continue,
                "textDocument/didClose" => {
                    documents.remove(uri);
                }
                "textDocument/didOpen" | "textDocument/didChange" => {
                    let Some(version) = header["version"].as_i64() else {
                        continue;
                    };
                    let contents = if method == "textDocument/didOpen" {
                        header["text"].as_str().map(String::from)
                    } else {
                        documents
                            .get(uri)
                            .filter(|old| version > old.version)
                            .and_then(|old| old.apply_changes(&params["contentChanges"]))
                    };
                    let Some(contents) = contents else {
                        continue;
                    };
                    let doc = Document::new(uri, &contents, version);
                    publication["version"] = json!(version);
                    publication["diagnostics"] = doc.diagnostics();
                    documents.insert(uri.into(), doc);
                }
                _ => continue,
            }
            let previous = if invalidate_all { Vec::new() } else { units };
            let (rebuilt, mut updates) =
                refresh_workspace(&documents, &folders, previous, local_path(uri));
            units = rebuilt;
            if !uri.is_empty() {
                updates.entry(uri.into()).or_insert(publication);
            }
            for params in updates.into_values() {
                send(
                    &mut output,
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params}),
                )?;
            }
            continue;
        };
        let result = match method {
            "initialize" if !started => {
                started = true;
                versioned_edits =
                    params["capabilities"]["workspace"]["workspaceEdit"]["documentChanges"] == true;
                folders.extend(folder_paths(&params["workspaceFolders"]));
                if let Some(root) = params["rootUri"].as_str().and_then(local_path) {
                    folders.insert(root);
                }
                units = refresh_workspace(&documents, &folders, Vec::new(), None).0;
                Ok(json!({"capabilities":{
                    "positionEncoding":"utf-16",
                    "textDocumentSync":2,
                    "workspace":{"workspaceFolders":{"supported":true,"changeNotifications":true}},
                    "semanticTokensProvider":{"legend":{"tokenTypes":features::TYPES,"tokenModifiers":["declaration"]},"full":true},
                    "signatureHelpProvider":{"triggerCharacters":["(",","]},
                    "inlayHintProvider":true,
                    "foldingRangeProvider":true,
                    "selectionRangeProvider":true,
                    "implementationProvider":true,
                    "codeActionProvider":{"codeActionKinds":["quickfix","source.organizeImports","source.removeUnusedImports","refactor.extract","refactor.inline"]},
                    "documentSymbolProvider":true,
                    "hoverProvider":true,
                    "definitionProvider":true,
                    "referencesProvider":true,
                    "workspaceSymbolProvider":true,
                    "completionProvider":{"triggerCharacters":["."]},
                    "documentFormattingProvider":true,
                    "renameProvider":{"prepareProvider":true}
                },"serverInfo":{"name":"tep","version":env!("CARGO_PKG_VERSION")}}))
            }
            _ if !started => Err((-32002, "server has not been initialized")),
            _ if stopped || method == "initialize" => Err((-32600, "invalid server state")),
            "shutdown" => {
                stopped = true;
                Ok(Value::Null)
            }
            "workspace/symbol" => {
                let query = params["query"].as_str().unwrap_or("");
                Ok(Value::Array(index::workspace_symbols(&units, query)))
            }
            "tep/expandMacro"
            | "textDocument/semanticTokens/full"
            | "textDocument/inlayHint"
            | "textDocument/signatureHelp"
            | "textDocument/implementation"
            | "textDocument/selectionRange"
            | "textDocument/codeAction"
            | "textDocument/foldingRange"
            | "textDocument/documentSymbol"
            | "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/completion"
            | "textDocument/formatting"
            | "textDocument/rename"
            | "textDocument/prepareRename" => {
                let indexed = local_path(uri).and_then(|path| {
                    units
                        .iter()
                        .find_map(|cu| {
                            let fid = cu.file_for_path(&path)?;
                            (fid == 0).then_some((cu, fid))
                        })
                        .or_else(|| {
                            units
                                .iter()
                                .find_map(|cu| cu.file_for_path(&path).map(|fid| (cu, fid)))
                        })
                });
                documents
                    .get(uri)
                    .ok_or((-32602, "open the document before querying it"))
                    .and_then(|d| {
                        d.request(method, params, indexed, &units)
                            .map_err(|msg| (-32602, msg))
                    })
            }
            _ => Err((-32601, "method not supported")),
        };
        let result = result.map(|mut value| {
            if versioned_edits {
                if method == "textDocument/rename" {
                    attach_versions(&mut value, &documents);
                } else if method == "textDocument/codeAction"
                    && let Some(actions) = value.as_array_mut()
                {
                    for action in actions {
                        attach_versions(&mut action["edit"], &documents);
                    }
                }
            }
            value
        });
        let response = match result {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err((code, msg)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}})
            }
        };
        send(&mut output, response)?;
    }
    Ok(i32::from(!stopped))
}

fn attach_versions(edit: &mut Value, documents: &BTreeMap<String, Document>) {
    let Some(map) = edit.as_object_mut() else {
        return;
    };
    let Some(Value::Object(changes)) = map.remove("changes") else {
        return;
    };
    let entries = changes
        .into_iter()
        .map(|(uri, edits)| {
            let version = documents.get(&uri).map(|d| d.version);
            json!({"textDocument":{"uri":uri,"version":version},"edits":edits})
        })
        .collect();
    map.insert("documentChanges".into(), Value::Array(entries));
}

// Only local, existing file URIs participate in package overlays. Decode
// percent escapes before canonicalizing so spaces in paths are preserved.
fn local_path(uri: &str) -> Option<PathBuf> {
    let raw = uri.strip_prefix("file://")?;
    if !raw.starts_with('/') {
        return None;
    }
    let mut bytes = raw.bytes();
    let mut path = Vec::new();
    while let Some(b) = bytes.next() {
        path.push(if b == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            b
        });
    }
    PathBuf::from(String::from_utf8(path).ok()?)
        .canonicalize()
        .ok()
}

fn folder_paths(value: &Value) -> impl Iterator<Item = PathBuf> + '_ {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| local_path(entry["uri"].as_str()?))
}

fn refresh_workspace(
    documents: &BTreeMap<String, Document>,
    folders: &BTreeSet<PathBuf>,
    previous: Vec<CheckedUnit>,
    changed: Option<PathBuf>,
) -> (Vec<CheckedUnit>, BTreeMap<String, Value>) {
    let mut overlays = BTreeMap::new();
    let mut open = BTreeMap::new();
    let mut roots = BTreeSet::new();
    for folder in folders {
        if folder.join("tep.toml").is_file() {
            roots.extend(package::discover_lsp_roots(folder));
        }
    }
    for (uri, doc) in documents {
        let Some(path) = local_path(uri) else {
            continue;
        };
        for root in package::discover_lsp_roots(&path) {
            roots.insert(root);
        }
        overlays.insert(path.clone(), doc.src.text.clone());
        open.insert(path, (uri, doc));
    }
    // A snapshot records the complete set of files visited by the compiler.
    // Keep independent package/target results across edits. Rebuild on external
    // changes, new targets, or updates to any source in this target's closure.
    let mut cache: BTreeMap<_, _> = previous
        .into_iter()
        .filter_map(|cu| {
            if changed
                .as_ref()
                .is_some_and(|p| cu.file_for_path(p).is_some())
            {
                return None;
            }
            Some((cu.db.0.first()?.path.clone(), cu))
        })
        .collect();
    let mut units: Vec<CheckedUnit> = Vec::new();
    let mut updates = BTreeMap::new();
    for root in roots {
        let Ok(graph) = package::Graph::inspect(&root) else {
            continue;
        };
        let Ok(mut targets) = graph.targets() else {
            continue;
        };
        let pkg_name = graph.node().name.clone();
        targets.extend(harness::files(&root.join("tests")).unwrap_or_default());
        let entry_count = targets.len();
        targets.extend(harness::files(&root.join("src")).unwrap_or_default());
        let mut visited = BTreeSet::new();
        for (i, entry) in targets.into_iter().enumerate() {
            if i >= entry_count && visited.contains(&entry) {
                continue;
            }
            let mut cu = if let Some(cu) = cache.remove(&entry) {
                cu
            } else {
                let Ok((unit, errors)) = modules::snapshot(&entry, Some(&graph), true, &overlays)
                else {
                    continue;
                };
                CheckedUnit::from_snapshot(Some(root.clone()), Some(pkg_name.clone()), unit, errors)
            };
            cu.dependencies = graph.node().deps.keys().cloned().collect();
            visited.extend(cu.db.0.iter().map(|s| s.path.clone()));
            for (file, source) in cu.db.0.iter().enumerate() {
                let Some(&(uri, doc)) = open.get(&source.path) else {
                    continue;
                };
                let local: Vec<_> = cu.errors.iter().filter(|d| d.span.file == file).collect();
                let diagnostics = cu.render_slice(&local, uri);
                if !local.is_empty() || !updates.contains_key(uri) {
                    updates.insert(
                        uri.clone(),
                        json!({"uri":uri,"version":doc.version,"diagnostics":diagnostics}),
                    );
                }
            }
            units.push(cu);
        }
    }
    (units, updates)
}
