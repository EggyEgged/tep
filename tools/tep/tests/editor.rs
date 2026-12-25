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

#[test]
fn unsaved_package_changes_recheck_open_importers_without_writing_locks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("test project");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("tep.toml"),
        "[package]\nname='sample'\nversion='1.0.0'\nedition='1'\n",
    )
    .unwrap();
    let file = |name: &str, text: &str| {
        let path = root.join(format!("src/{name}.tep"));
        std::fs::write(&path, text).unwrap();
        let uri = format!("file://{}", path.display()).replace(' ', "%20");
        json!({"uri":uri,"version":1,"text":text})
    };
    let main = file(
        "main",
        "import sample\nfn main() -> i32:\n    return sample.value()\n",
    );
    let lib = file("lib", "pub fn value() -> i32:\n    return 3\n");
    let replies = rpc(&[
        json!({"id":1,"method":"initialize","params":{}}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":main}}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":lib}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":lib["uri"],"version":2},"contentChanges":[{"text":"pub fn value() -> bool:\n    return true\n"}]}}),
        json!({"method":"textDocument/didClose","params":{"textDocument":lib}}),
        json!({"id":2,"method":"shutdown"}),
        json!({"method":"exit"}),
    ]);
    let diagnostics: Vec<_> = replies
        .iter()
        .filter(|r| r["params"]["uri"] == main["uri"])
        .map(|r| &r["params"]["diagnostics"])
        .collect();
    assert_eq!(diagnostics.len(), 4, "{replies:?}");
    assert_eq!(diagnostics[0], &json!([]));
    assert!(
        diagnostics[2][0]["message"]
            .as_str()
            .unwrap()
            .contains("bool")
    );
    assert_eq!(diagnostics[3], &json!([]));
    assert!(!root.join("tep.lock").exists());
}

#[test]
fn loose_buffer_uses_bundled_library_types() {
    let uri = "untitled:reader";
    let text = "import std.fs\nimport std.io\nfn main() -> Result[(), io.Error]:\n    let f = fs.open(\"notes\")?\n    var reader = io.BufReader.new(f)\n    let _ = reader.read_line()?\n    return Ok(())\n";
    let replies = rpc(&[
        json!({"id":1,"method":"initialize","params":{}}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":1,"text":text}}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":text.replace("read_line()", "read_line(3)")} ]}}),
        json!({"id":2,"method":"shutdown"}),
        json!({"method":"exit"}),
    ]);
    assert_eq!(replies[1]["params"]["diagnostics"], json!([]));
    assert_eq!(replies[2]["params"]["diagnostics"][0]["code"], "E0301");
}

#[test]
fn cross_package_navigation_hover_references_workspace_symbols_and_dot_completion() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("my workspace");
    let shared = root.join("shared");
    let app = root.join("app");
    std::fs::create_dir_all(shared.join("src")).unwrap();
    std::fs::create_dir_all(app.join("src")).unwrap();
    std::fs::write(
        root.join("tep.toml"),
        "[workspace]\nmembers = ['shared', 'app']\n",
    )
    .unwrap();
    std::fs::write(
        shared.join("tep.toml"),
        "[package]\nname = 'shared'\nversion = '1.0.0'\nedition = '1'\n",
    )
    .unwrap();
    std::fs::write(
        app.join("tep.toml"),
        "[package]\nname = 'app'\nversion = '1.0.0'\nedition = '1'\n[dependencies]\ncommon = { path = '../shared', version = '1' }\n",
    )
    .unwrap();
    let lib_src = "## A labeled counter.\npub struct Counter:\n    ## Current count value.\n    pub count: i32\n\n## Displayable label contract.\npub trait Label:\n    fn label(&self) -> i32\n\nimpl Counter:\n    ## Build a new counter.\n    pub fn new(start: i32) -> Counter:\n        return Counter(count=start)\n\n    ## Return incremented count.\n    pub fn next(&self) -> i32:\n        return self.count + 1\n\nimpl Label for Counter:\n    fn label(&self) -> i32:\n        return self.count\n\n## Greet a caller.\npub fn greet(x: i32) -> i32:\n    return x + 1\n";
    let main_src = "import common\nfn main() -> i32:\n    let c = common.Counter.new(4)\n    let _a = c.count\n    let _b = c.next()\n    return common.greet(1)\n";
    let lib_path = shared.join("src/lib.tep");
    let main_path = app.join("src/main.tep");
    std::fs::write(&lib_path, lib_src).unwrap();
    std::fs::write(&main_path, main_src).unwrap();
    let lib_canon = lib_path.canonicalize().unwrap();
    let main_canon = main_path.canonicalize().unwrap();
    let lib_uri = format!("file://{}", lib_canon.display()).replace(' ', "%20");
    let main_uri = format!("file://{}", main_canon.display()).replace(' ', "%20");

    let replies = rpc(&[
        json!({"id":1,"method":"initialize","params":{}}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":main_uri,"version":1,"text":main_src}}}),
        // 2: goto-def on `common.greet`
        json!({"id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":5,"character":20}}}),
        // 3: goto-def on `import common`
        json!({"id":3,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":0,"character":10}}}),
        // 4: goto-def on `c.count`
        json!({"id":4,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":17}}}),
        // 5: goto-def on local `c`
        json!({"id":5,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":13}}}),
        // 6: hover on `common.greet`
        json!({"id":6,"method":"textDocument/hover","params":{"textDocument":{"uri":main_uri},"position":{"line":5,"character":20}}}),
        // 7: hover on local `c`
        json!({"id":7,"method":"textDocument/hover","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":13}}}),
        // 8: hover on field `c.count`
        json!({"id":8,"method":"textDocument/hover","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":17}}}),
        // 9: hover on method `c.next`
        json!({"id":9,"method":"textDocument/hover","params":{"textDocument":{"uri":main_uri},"position":{"line":4,"character":17}}}),
        // 10: references on `common.greet` including decl
        json!({"id":10,"method":"textDocument/references","params":{"textDocument":{"uri":main_uri},"position":{"line":5,"character":20},"context":{"includeDeclaration":true}}}),
        // 11: references on `common.greet` excluding decl
        json!({"id":11,"method":"textDocument/references","params":{"textDocument":{"uri":main_uri},"position":{"line":5,"character":20},"context":{"includeDeclaration":false}}}),
        // 12: workspace/symbol for "Counter"
        json!({"id":12,"method":"workspace/symbol","params":{"query":"Counter"}}),
        // 13: dot completion on `common.`
        json!({"id":13,"method":"textDocument/completion","params":{"textDocument":{"uri":main_uri},"position":{"line":5,"character":18}}}),
        // 14: dot completion on `c.`
        json!({"id":14,"method":"textDocument/completion","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":15}}}),
        // Open shared lib for hierarchical documentSymbol check.
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":lib_uri,"version":1,"text":lib_src}}}),
        // 15: hierarchical documentSymbol on `shared/src/lib.tep`
        json!({"id":15,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":lib_uri}}}),
        json!({"id":16,"method":"shutdown"}),
        json!({"method":"exit"}),
    ]);

    let by_id = |id: i64| replies.iter().find(|r| r["id"] == id).unwrap();

    // Cross-package goto-def uses percent-encoded file:// URI.
    let greet_def = &by_id(2)["result"];
    assert_eq!(greet_def["uri"], lib_uri, "{greet_def}");
    assert_eq!(greet_def["range"]["start"]["line"], 23, "{greet_def}");

    let import_def = &by_id(3)["result"];
    assert_eq!(import_def["uri"], lib_uri, "{import_def}");

    let field_def = &by_id(4)["result"];
    assert_eq!(field_def["uri"], lib_uri, "{field_def}");
    assert_eq!(field_def["range"]["start"]["line"], 3, "{field_def}");

    let local_def = &by_id(5)["result"];
    assert_eq!(local_def["uri"], main_uri, "{local_def}");
    assert_eq!(local_def["range"]["start"]["line"], 2, "{local_def}");

    assert!(
        by_id(6)["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Greet a caller")
    );
    assert!(
        by_id(7)["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Counter")
    );
    let field_hover = by_id(8)["result"]["contents"]["value"].as_str().unwrap();
    assert!(
        field_hover.contains("i32") && field_hover.contains("Current count value"),
        "{field_hover}"
    );
    assert!(
        by_id(9)["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Return incremented count")
    );

    let refs_all = by_id(10)["result"].as_array().unwrap();
    assert_eq!(refs_all.len(), 2, "{refs_all:?}");
    assert!(refs_all.iter().any(|r| r["uri"] == lib_uri));
    assert!(refs_all.iter().any(|r| r["uri"] == main_uri));

    let refs_no_decl = by_id(11)["result"].as_array().unwrap();
    assert_eq!(refs_no_decl.len(), 1, "{refs_no_decl:?}");
    assert_eq!(refs_no_decl[0]["uri"], main_uri);

    let ws_syms = by_id(12)["result"].as_array().unwrap();
    assert!(
        ws_syms
            .iter()
            .any(|s| s["name"] == "Counter" && s["location"]["uri"] == lib_uri),
        "{ws_syms:?}"
    );

    let mod_comp = by_id(13)["result"].as_array().unwrap();
    for expected in ["Counter", "Label", "greet"] {
        assert!(
            mod_comp.iter().any(|c| c["label"] == expected),
            "missing {expected} in {mod_comp:?}"
        );
    }

    let val_comp = by_id(14)["result"].as_array().unwrap();
    for expected in ["count", "next", "label"] {
        assert!(
            val_comp.iter().any(|c| c["label"] == expected),
            "missing {expected} in {val_comp:?}"
        );
    }

    let doc_syms = by_id(15)["result"].as_array().unwrap();
    let counter = doc_syms.iter().find(|s| s["name"] == "Counter").unwrap();
    let children = counter["children"].as_array().unwrap();
    assert!(children.iter().any(|c| c["name"] == "count"));
    assert!(children.iter().any(|c| c["name"] == "new"));
    assert!(children.iter().any(|c| c["name"] == "next"));
    let trait_impl = doc_syms
        .iter()
        .find(|s| {
            s["name"]
                .as_str()
                .unwrap()
                .contains("impl Label for Counter")
        })
        .unwrap();
    assert!(
        trait_impl["children"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "label")
    );

    assert!(!root.join("tep.lock").exists());
    assert!(!shared.join("tep.lock").exists());
    assert!(!app.join("tep.lock").exists());
}
