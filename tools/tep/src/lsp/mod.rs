//! Stdio JSON-RPC. Every edit publishes diagnostics for its own immutable,
//! in-memory version. No disk changes, builds or dependency resolution.
mod document;
use super::*;
use document::Document;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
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
            send(
                &mut output,
                json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":publication}),
            )?;
            continue;
        };
        let result = match method {
            "initialize" if !started => {
                started = true;
                Ok(json!({"capabilities":{
                    "positionEncoding":"utf-16","textDocumentSync":1,"documentSymbolProvider":true,
                    "hoverProvider":true,"definitionProvider":true,"completionProvider":{},
                    "documentFormattingProvider":true,"renameProvider":{"prepareProvider":true}
                },"serverInfo":{"name":"tep","version":env!("CARGO_PKG_VERSION")}}))
            }
            _ if !started => Err((-32002, "server has not been initialized")),
            _ if stopped || method == "initialize" => Err((-32600, "invalid server state")),
            "shutdown" => {
                stopped = true;
                Ok(Value::Null)
            }
            "textDocument/documentSymbol"
            | "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/completion"
            | "textDocument/formatting"
            | "textDocument/rename"
            | "textDocument/prepareRename" => documents
                .get(uri)
                .ok_or((-32602, "open the document before querying it"))
                .and_then(|d| d.request(method, params).map_err(|msg| (-32602, msg))),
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
