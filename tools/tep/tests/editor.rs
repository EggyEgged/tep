use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn rpc(messages: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stream = child.stdin.take().unwrap();
    for msg in messages {
        let mut message = msg.clone();
        message["jsonrpc"] = json!("2.0");
        let text = message.to_string();
        write!(stream, "Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
    }
    drop(stream);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut response = std::str::from_utf8(&output.stdout).unwrap();
    let mut values = vec![];
    while !response.is_empty() {
        let (header, body) = response.split_once("\r\n\r\n").unwrap();
        let n = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        values.push(serde_json::from_str(&body[..n]).unwrap());
        response = &body[n..];
    }
    values
}

#[test]
fn open_edit_navigate_rename_and_close() {
    let uri = "file:///app.tep";
    let text =
        "## Double input\nfn twice(x:i32)->i32:\n    return x+x\nfn main():\n    print(twice(21))";
    let doc = json!({"uri":uri});
    let query = |id, method: &str| {
        json!({"id":id,"method":format!("textDocument/{method}"),"params":{
        "textDocument":doc,"position":{"line":4,"character":12},"newName":"double"}})
    };
    let edit = |version, src: &str| {
        json!({"method":"textDocument/didChange","params":{
        "textDocument":{"uri":uri,"version":version},"contentChanges":[{"text":src}]}})
    };
    let output = rpc(&[
        json!({"id":1,"method":"initialize","params":{}}),
        json!({"method":"initialized"}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":1,"text":text}}}),
        query(2, "definition"),
        query(3, "hover"),
        query(4, "completion"),
        query(5, "documentSymbol"),
        query(6, "formatting"),
        query(7, "prepareRename"),
        query(8, "rename"),
        edit(3, "fn main():\n    let word = \"🐍\" + true"),
        edit(2, text),
        edit(4, "fn main():\n    let x = 1\n    x = 2"),
        json!({"method":"textDocument/didClose","params":{"textDocument":doc}}),
        json!({"id":9,"method":"unknown"}),
        json!({"id":10,"method":"shutdown"}),
        json!({"method":"exit"}),
    ]);
    assert_eq!(output.len(), 14);
    assert_eq!(
        output[0]["result"]["capabilities"]["positionEncoding"],
        "utf-16"
    );
    assert_eq!(output[1]["params"]["diagnostics"], json!([]));
    assert_eq!(
        output[2]["result"]["range"]["start"],
        json!({"line":1,"character":3})
    );
    assert!(
        output[3]["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Double input")
    );
    assert_eq!(output[4]["result"][0]["label"], "twice");
    assert_eq!(output[5]["result"][1]["name"], "main");
    assert!(
        output[6]["result"][0]["newText"]
            .as_str()
            .unwrap()
            .contains("x + x")
    );
    assert_eq!(output[7]["result"]["start"]["character"], 10);
    assert_eq!(
        output[8]["result"]["changes"][uri]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(output[9]["params"]["version"], 3);
    assert_eq!(output[9]["params"]["diagnostics"][0]["code"], "E0301");
    assert_eq!(
        output[9]["params"]["diagnostics"][0]["range"]["end"]["character"],
        26
    );
    assert_eq!(output[10]["params"]["diagnostics"][0]["code"], "E0402");
    assert_eq!(output[11]["params"]["diagnostics"], json!([]));
    assert_eq!(output[12]["error"]["code"], -32601);
    assert_eq!(output[13]["result"], Value::Null);
}
