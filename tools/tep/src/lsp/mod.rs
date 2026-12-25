//! Stdio JSON-RPC. Every edit publishes diagnostics for its own immutable,
//! in-memory version. Package and workspace checks read local paths without
//! writing lockfiles or building.
mod document;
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
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut documents = BTreeMap::<String, Document>::new();
    let mut units = Vec::<CheckedUnit>::new();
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
            if !started || stopped || uri.is_empty() {
                continue;
            }
            let mut publication = json!({"uri":uri,"diagnostics":[]});
            match method {
                "textDocument/didClose" => {
                    documents.remove(uri);
                }
                "textDocument/didOpen" | "textDocument/didChange" => {
                    let Some(version) = header["version"].as_i64() else {
                        continue;
                    };
                    let text = if method == "textDocument/didOpen" {
                        &header["text"]
                    } else {
                        if documents.get(uri).is_none_or(|old| version <= old.version) {
                            continue;
                        }
                        let Some(change) =
                            params["contentChanges"].as_array().and_then(|a| a.last())
                        else {
                            continue;
                        };
                        if change.get("range").is_some() {
                            continue;
                        }
                        &change["text"]
                    };
                    let Some(contents) = text.as_str() else {
                        continue;
                    };
                    let doc = Document::new(uri, contents, version);
                    publication["version"] = json!(version);
                    publication["diagnostics"] = doc.diagnostics();
                    documents.insert(uri.into(), doc);
                }
                _ => continue,
            }
            let (rebuilt, mut updates) = refresh_workspace(&documents);
            units = rebuilt;
            updates.entry(uri.into()).or_insert(publication);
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
                Ok(json!({"capabilities":{
                    "positionEncoding":"utf-16",
                    "textDocumentSync":1,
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
            "textDocument/documentSymbol"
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

fn refresh_workspace(
    documents: &BTreeMap<String, Document>,
) -> (Vec<CheckedUnit>, BTreeMap<String, Value>) {
    let mut overlays = BTreeMap::new();
    let mut open = BTreeMap::new();
    let mut roots = BTreeSet::new();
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
    let mut units = Vec::new();
    let mut updates = BTreeMap::new();
    for root in roots {
        let Ok(graph) = package::Graph::inspect(&root) else {
            continue;
        };
        let Ok(mut targets) = graph.targets() else {
            continue;
        };
        let pkg_name = graph.node().name.clone();
        // Also check any open integration test files under `<root>/tests`.
        let tests_dir = root.join("tests");
        for path in open.keys() {
            if path.starts_with(&tests_dir) && !targets.contains(path) {
                targets.push(path.clone());
            }
        }
        for entry in targets {
            let is_test = entry.starts_with(&tests_dir);
            let Ok((unit, errors)) = modules::snapshot(&entry, Some(&graph), is_test, &overlays)
            else {
                continue;
            };
            let cu = CheckedUnit::from_snapshot(
                Some(root.clone()),
                Some(pkg_name.clone()),
                unit,
                errors,
            );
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
