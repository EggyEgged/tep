//! Drive the public stdio protocol with no editor or network dependency.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn session(
    uri: &str,
    text: &str,
    root: Option<&str>,
    requests: Vec<(&str, Value)>,
) -> (Vec<Value>, Vec<Value>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stream = child.stdin.take().unwrap();
    let mut send = |mut v: Value| {
        v["jsonrpc"] = json!("2.0");
        let text = v.to_string();
        write!(stream, "Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
    };
    send(json!({"id":1,"method":"initialize","params":{"rootUri":root}}));
    send(json!({"method":"initialized"}));
    send(
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":1,"text":text}}}),
    );
    for (i, (method, mut params)) in requests.into_iter().enumerate() {
        params["textDocument"]["uri"] = json!(uri);
        if method == "textDocument/didChange" {
            send(json!({"method":method,"params":params}));
        } else {
            send(json!({"id":i+2,"method":method,"params":params}));
        }
    }
    send(json!({"id":1000,"method":"shutdown"}));
    send(json!({"method":"exit"}));
    drop(stream);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut data = std::str::from_utf8(&output.stdout).unwrap();
    let mut results = vec![];
    let mut diagnostics = vec![];
    while !data.is_empty() {
        let (header, body) = data.split_once("\r\n\r\n").unwrap();
        let n = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse()
            .unwrap();
        let (message, next) = body.split_at(n);
        let payload: Value = serde_json::from_str(message).unwrap();
        if payload["method"] == "textDocument/publishDiagnostics" {
            diagnostics.push(payload["params"].clone());
        } else {
            assert!(payload.get("error").is_none(), "{payload}");
            results.push(payload["result"].clone());
        }
        data = next;
    }
    (results, diagnostics)
}
fn pos(line: u32, character: u32) -> Value {
    json!({"line":line,"character":character})
}
fn range(line: u32, start: u32, end: u32) -> Value {
    json!({"start":pos(line,start),"end":pos(line,end)})
}
fn action(line: u32, start: u32, end: u32) -> (&'static str, Value) {
    (
        "textDocument/codeAction",
        json!({"range":range(line,start,end),"context":{"diagnostics":[]}}),
    )
}
fn has(actions: &Value, title: &str) -> bool {
    actions
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["title"].as_str().unwrap().starts_with(title))
}

#[test]
fn incremental_batches_signature_help_tokens_hints_folding_and_extract() {
    let text = "fn add(a: i32, b: i32) -> i32:\n    return a + b\nfn main():\n    let n = 7\n    print(add(n, 4))\n    print(\"🐍\")\n";
    let (r, d) = session(
        "untitled:features",
        text,
        None,
        vec![
            ("textDocument/semanticTokens/full", json!({})),
            ("textDocument/signatureHelp", json!({"position":pos(4,17)})),
            ("textDocument/inlayHint", json!({"range":range(3,0,13)})),
            ("textDocument/foldingRange", json!({})),
            (
                "textDocument/selectionRange",
                json!({"positions":[pos(4,11)]}),
            ),
            action(1, 11, 16),
            action(3, 8, 8),
            (
                "textDocument/rename",
                json!({"position":pos(3,8),"newName":"count"}),
            ),
            (
                "textDocument/didChange",
                json!({"textDocument":{"version":2},"contentChanges":[
                    {"range":range(5,11,13),"text":"hello 🐍"},
                    {"range":range(5,20,20),"text":" + true"}
                ]}),
            ),
        ],
    );
    assert_eq!(r[0]["capabilities"]["textDocumentSync"], 2);
    assert!(r[1]["data"].as_array().unwrap().len() >= 25);
    assert_eq!(r[2]["activeParameter"], 1, "{:?}", r[2]);
    assert_eq!(r[3][0]["label"], ": i32", "{r:?}");
    assert_eq!(r[4][0]["endLine"], 1);
    assert_eq!(r[5][0]["range"], range(4, 10, 13));
    assert!(
        has(&r[6], "Extract variable") && has(&r[6], "Extract function"),
        "{r:?}"
    );
    assert!(has(&r[7], "Inline variable"), "{r:?}");
    assert_eq!(
        r[8]["changes"]["untitled:features"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(d[0]["diagnostics"], json!([]));
    assert_eq!(d[1]["version"], 2, "{d:?}");
    assert_eq!(d[1]["diagnostics"][0]["code"], "E0301", "{d:?}");
}

#[test]
fn quick_fixes_and_implementation_lookup() {
    let text = "import std.time\nimport std.fs\ntrait Label:\n    fn label(&self) -> i32\nstruct Example:\n    n: i32\nimpl Label for Example:\n    fn label(&self) -> i32:\n        return self.n\n";
    let (r, _) = session(
        "untitled:quick",
        text,
        None,
        vec![
            ("textDocument/implementation", json!({"position":pos(2,7)})),
            action(1, 8, 8),
        ],
    );
    assert_eq!(r[1][0]["range"]["start"]["line"], 6, "{r:?}");
    assert!(
        has(&r[2], "Organize imports") && has(&r[2], "Remove unused imports"),
        "{r:?}"
    );
    let (_, d) = session(
        "untitled:issues",
        "fn main():\n    let n = 1\n    n = 2\n",
        None,
        vec![],
    );
    assert_eq!(d[0]["diagnostics"][0]["code"], "E0402");
    for (source, line, title) in [
        (
            "fn main():\n    let n = 1\n    n = 2\n",
            2,
            "Make binding mutable",
        ),
        (
            "fn main():\n    match true:\n        case true:\n            pass\n",
            1,
            "Add missing case false",
        ),
        (
            "trait A:\n    fn x(&self) -> i32\n    fn y(&self) -> i32\nstruct B:\n    n: i32\nimpl A for B:\n    fn y(&self) -> i32:\n        return self.n\n",
            5,
            "Implement missing trait methods",
        ),
        ("fn main():\n    fs.open(\"file\")\n", 1, "import std.fs"),
    ] {
        let (r, d) = session("untitled:issue", source, None, vec![action(line, 4, 4)]);
        assert!(has(&r[1], title), "{title} {r:?} {d:?}");
    }
}

#[test]
fn workspace_rename_and_macro_origin_navigation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("tep.toml"),
        "[package]\nname='demo'\nversion='1.0.0'\nedition='1'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/lib.tep"),
        "pub macro square(x: expr) = x * x\npub fn offset(x: i32) -> i32:\n    return x + 1\n",
    )
    .unwrap();
    fs::write(
        root.join("src/other.tep"),
        "fn hidden_function():\n    pass\n",
    )
    .unwrap();
    let main = "import demo.square\nimport demo\nfn main():\n    print(demo.offset(square!(3)))\n";
    fs::write(root.join("src/main.tep"), main).unwrap();
    let folder = format!("file://{}", root.canonicalize().unwrap().display()).replace(' ', "%20");
    let uri = format!("{folder}/src/main.tep");
    let lib = format!("{folder}/src/lib.tep");
    let (r, d) = session(
        &uri,
        main,
        Some(&folder),
        vec![
            ("workspace/symbol", json!({"query":"hidden_function"})),
            ("textDocument/definition", json!({"position":pos(3,23)})),
            ("tep/expandMacro", json!({})),
            (
                "textDocument/rename",
                json!({"position":pos(3,17),"newName":"shift"}),
            ),
            (
                "textDocument/didChange",
                json!({"textDocument":{"version":2},"contentChanges":[{"text":main.replace("!(3)","!(true)") }]}),
            ),
        ],
    );
    assert_eq!(r[1][0]["name"], "hidden_function");
    assert_eq!(r[2]["uri"], lib);
    assert!(r[3].as_str().unwrap().contains(" * "));
    assert_eq!(r[4]["changes"][&uri][0]["newText"], "shift");
    assert_eq!(r[4]["changes"][&lib][0]["newText"], "shift");
    assert_eq!(
        d[1]["diagnostics"][0]["relatedInformation"][0]["location"]["uri"], lib,
        "{d:?}"
    );
    assert!(!root.join("tep.lock").exists());
}

#[test]
fn incomplete_generic_field_uses_a_speculative_checked_snapshot() {
    let text = "struct Pair[A, B]:\n    first: A\n    second: B\nfn main():\n    let pair = Pair(first=10, second=true)\n    pair.\n";
    let (r, d) = session(
        "untitled:editing",
        text,
        None,
        vec![("textDocument/completion", json!({"position":pos(5,9)}))],
    );
    let list = r[1].as_array().unwrap();
    for field in ["first: i32", "second: bool"] {
        assert!(list.iter().any(|item| item["detail"] == field), "{r:?}");
    }
    assert!(!d[0]["diagnostics"].as_array().unwrap().is_empty());
}
