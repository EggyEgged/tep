//! Native debugger acceptance tests. Run on Linux with LLVM and Python-enabled GDB.
#![cfg(target_os = "linux")]
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn session(source: &str, commands: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("probe.tep"), source).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_tep"))
        .current_dir(dir.path())
        .args(["debug", "probe.tep"])
        .env("XDG_CACHE_HOME", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "set pagination off\nset confirm off\n{commands}\nquit"
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{log}");
    log
}

#[test]
fn native_debug_session() {
    let log = session(
        r#"fn bump(n: i32) -> i32:
    let value = n + 1
    return value

fn main():
    let total = bump(41)
    print(total)
"#,
        "break probe.tep:2 if n == 41\nrun\ninfo args\nnext\ninfo locals\nprint value + n\ninfo threads\nbacktrace\nfinish\nnext\ninfo locals\ncontinue",
    );
    for expected in [
        "tep.bump",
        "probe.tep:2",
        "n = 41",
        "value = 42",
        "= 83",
        "Thread",
        "tep.main",
        "total = 42",
        "exited normally",
    ] {
        assert!(log.contains(expected), "missing {expected} in {log}");
    }
}

#[test]
fn inspect_aggregates_and_panic() {
    let src = r#"import alloc.collections.HashMap

struct Label:
    value: i32

enum Answer:
    No
    Yes(i32, bool)

fn main():
    let text = String.from("happy")
    let values: Vec[i32] = [4, 5, 6]
    let array: [i32; 3] = [7, 8, 9]
    let slice: &[i32] = &array
    let label = Label(value=15)
    let ptr = &label
    let answer = Answer.Yes(123, true)
    let maybe = Some(117)
    let result: Result[i32, i32] = Err(44)
    var ages: HashMap[String, i32] = HashMap.new()
    let _ = ages.insert(String.from("Ada"), 25)
    panic("probe failed")
"#;
    let log = session(
        src,
        "break probe.tep:22\nrun\ninfo locals\nprint *ptr\ncontinue",
    );
    for expected in [
        r#"text = "happy""#,
        "Vec[i32] len=3 = {4, 5, 6}",
        "array = {7, 8, 9}",
        "&[i32] len=3",
        "$1 = {value = 15}",
        "Yes = {123, true}",
        "Some = {117}",
        "Err = {44}",
        r#"HashMap len=1 = {["Ada"] = 25}"#,
        "Abort backtrace",
        "tep_rt_panic",
        "probe.tep:22",
    ] {
        assert!(log.contains(expected), "missing {expected} in {log}");
    }
}

#[test]
fn project_binary_and_release_symbols() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("tep.toml"),
        "[package]\nname='probe'\nversion='0.1.0'\nedition='1'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/lib.tep"),
        "pub fn value() -> i32:\n    return 123\n",
    )
    .unwrap();
    fs::write(root.join("src/main.tep"), "fn main():\n    print(42)\n").unwrap();
    for profile in ["dev", "release"] {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .current_dir(root)
            .args(["debug", "--profile", profile, "--build-only", "binary"])
            .env("XDG_CACHE_HOME", root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let info = Command::new("llvm-dwarfdump")
            .current_dir(root)
            .args(["--verify", "binary"])
            .output()
            .unwrap();
        assert!(info.status.success(), "{info:?}");
        let info = Command::new("llvm-dwarfdump")
            .current_dir(root)
            .args(["--debug-line", "binary"])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&info.stdout).contains("main.tep"),
            "{info:?}"
        );
    }
}

#[test]
fn dap_advertises_native_debugger_capabilities() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(["debug", "--dap"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (seq, command) in [(1, "initialize"), (2, "disconnect")] {
        let msg = serde_json::json!({"type":"request", "seq":seq, "command":command, "arguments":{"adapterID":"tep"}}).to_string();
        write!(input, "Content-Length: {}\r\n\r\n{}", msg.len(), msg).unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let messages = String::from_utf8(output.stdout).unwrap();
    let mut replies = messages
        .split("Content-Length: ")
        .skip(1)
        .map(|m| {
            serde_json::from_str::<serde_json::Value>(m.split_once("\r\n\r\n").unwrap().1).unwrap()
        })
        .filter(|m| m["type"] == "response");
    let init = replies.next().unwrap();
    assert_eq!(init["success"], true);
    assert_eq!(init["body"]["supportsConditionalBreakpoints"], true);
    assert_eq!(replies.next().unwrap()["command"], "disconnect");
}
