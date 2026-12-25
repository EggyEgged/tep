use std::{fs, process::Command};
fn tep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tep"))
}

#[test]
fn build_guard_and_stale_run() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("app.tep");
    let bin = dir.path().join("app");
    fs::write(&src, "fn main():\n    print(123)").unwrap();
    fs::write(&bin, "user contents").unwrap();
    assert!(
        !tep()
            .arg("build")
            .arg(&src)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(&bin).unwrap(), "user contents");
    fs::remove_file(&bin).unwrap();
    assert!(tep().arg("build").arg(&src).status().unwrap().success());
    let second = tep()
        .args(["build", "--verbose"])
        .arg(&src)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&second.stderr).contains("Fresh"));
    let original = fs::read(&bin).unwrap();
    fs::write(&src, "fn main():\n    let x = 0\n    x += 1").unwrap();
    for action in ["check", "build", "run"] {
        let result = tep()
            .arg(action)
            .arg(&src)
            .args(["--message-format", "json"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stderr.is_empty());
        let json: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(json["code"], "E0402");
        assert_eq!(json["primary"]["start"], 29);
    }
    assert_eq!(original, fs::read(&bin).unwrap());
}

#[test]
fn launch_status_and_artifacts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.tep");
    fs::write(&path, "fn main() -> i32:\n    return 23").unwrap();
    assert_eq!(
        tep()
            .arg("run")
            .arg(&path)
            .args(["--", "--mine"])
            .status()
            .unwrap()
            .code(),
        Some(23)
    );
    for (arg, ext) in [("asm", "s"), ("obj", "o")] {
        assert!(
            tep()
                .arg("build")
                .arg(&path)
                .args(["--emit", arg])
                .status()
                .unwrap()
                .success()
        );
        assert!(path.with_extension(ext).metadata().unwrap().len() > 0);
    }
    for emit in ["tokens", "ast", "typed", "mir", "ir"] {
        let result = tep()
            .arg("build")
            .arg(&path)
            .args(["--emit", emit])
            .output()
            .unwrap();
        assert!(result.status.success() && !result.stdout.is_empty());
    }
}

#[test]
fn source_read_failure_is_a_diagnostic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("directory.tep");
    fs::create_dir(&path).unwrap();
    let result = tep().arg("check").arg(&path).output().unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("directory.tep"));
}

#[test]
fn callback_and_object_diagnostics_are_structured() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("abstract.tep");
    for (src, code, token) in [
        ("fn main():\n    let x=2\n    x()", "E0303", "x()"),
        (
            "trait Bad:\n    fn consume(self)\nfn f(x: &dyn Bad):\n    pass\nfn main():\n    pass",
            "E0504",
            "Bad):",
        ),
        (
            "fn main():\n    var x=1\n    let f=|n| n+x\n    x=2\n    print(f(0))",
            "E0410",
            "x=2",
        ),
    ] {
        fs::write(&path, src).unwrap();
        let out = tep()
            .arg("check")
            .arg(&path)
            .args(["--message-format", "json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let error: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(error["code"], code);
        assert_eq!(
            error["primary"]["start"],
            src.rfind(token).unwrap(),
            "{error}"
        );
    }
}

#[test]
fn configurable_width_and_public_documentation_lint() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("lib.tep");
    fs::write(
        &file,
        "pub fn combine(first:i32,second:i32,third:i32)->i32:\n    return first+second+third\n",
    )
    .unwrap();
    let fmt = || {
        tep()
            .args(["fmt", "--width", "36"])
            .arg(&file)
            .output()
            .unwrap()
    };
    assert!(fmt().status.success());
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("combine(\n    first: i32,"));
    assert!(fmt().status.success());
    assert_eq!(text, fs::read_to_string(&file).unwrap());
    let lint = || {
        tep()
            .args(["lint", "--lib", "--missing-docs", "--deny-warnings"])
            .arg(&file)
            .output()
            .unwrap()
    };
    let missing = lint();
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("W0902"));
    fs::write(&file, format!("## Add three integers.\n{text}")).unwrap();
    assert!(lint().status.success());
}

#[test]
fn lint_extended_missing_docs_and_local_lints() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib.tep");
    fs::write(
        &lib,
        "## Struct doc.\npub struct Boxed:\n    pub value: i32\n\n## Enum doc.\npub enum Mode:\n    On\n\n## Trait doc.\npub trait Show:\n    fn show(&self) -> i32\n\npub unsafe fn danger():\n    pass\n",
    )
    .unwrap();
    let missing = tep()
        .args(["lint", "--lib", "--missing-docs", "--deny-warnings"])
        .arg(&lib)
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("value"), "{stderr}");
    assert!(stderr.contains("On"), "{stderr}");
    assert!(stderr.contains("show"), "{stderr}");
    assert!(stderr.contains("danger"), "{stderr}");

    let app = dir.path().join("app.tep");
    fs::write(
        &app,
        "import std.time\nfn main():\n    let unused = 1\n    var stay = 2\n    print(stay)\n",
    )
    .unwrap();
    let lint_out = tep()
        .args(["lint", "--deny-warnings"])
        .arg(&app)
        .output()
        .unwrap();
    assert_eq!(lint_out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&lint_out.stderr);
    assert!(stderr.contains("W0903"), "{stderr}");
    assert!(stderr.contains("W0904"), "{stderr}");
    assert!(stderr.contains("W0905"), "{stderr}");

    fs::write(
        &app,
        "fn main():\n    let _unused = 1\n    let stay = 2\n    print(stay)\n",
    )
    .unwrap();
    assert!(
        tep()
            .args(["lint", "--deny-warnings"])
            .arg(&app)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn test_harness_links_native_libraries() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let c = root.join("answer.c");
    fs::write(&c, "int answer_num(void) { return 42; }").unwrap();
    assert!(
        Command::new("gcc")
            .arg("-c")
            .arg(&c)
            .arg("-o")
            .arg(root.join("answer.o"))
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("ar")
            .args(["rcs"])
            .arg(root.join("libanswer.a"))
            .arg(root.join("answer.o"))
            .status()
            .unwrap()
            .success()
    );
    let src = root.join("linked.tep");
    fs::write(
        &src,
        "@link(\"answer\")\nextern \"C\" fn answer_num() -> i32\ntest \"linked\":\n    unsafe:\n        assert(answer_num() == 42)\n",
    )
    .unwrap();
    let out = tep()
        .env("LIBRARY_PATH", root)
        .arg("test")
        .arg(&src)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"1 passed, 0 failed\n");
}

#[test]
fn hosted_ownership_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("boundary.tep");
    for (code, program) in [
        (
            "E0505",
            r#"import std.sync
import std.task
async fn bad() -> i32:
    let m = sync.Mutex.new(5)
    let g = m.lock()
    await task.yield_now()
    return *g
async fn main():
    let t = task.spawn(bad())
    print(await t.join())
"#,
        ),
        (
            "E0410",
            r#"async fn view(a: &String) -> usize:
    return a.len()

async fn main():
    let a = String.from("abc")
    let f = view(&a)
    drop(a)
    print(await f)
"#,
        ),
        (
            "E0505",
            r#"import std.sync
import std.thread

fn main():
    let rc = sync.Rc.new(7)
    let h = thread.spawn(move || *rc).expect("spawn")
    print(h.join())
"#,
        ),
        (
            "E0411",
            r#"import std.thread
fn escape(s: &thread.Scope) -> thread.ScopedJoinHandle[i32]:
    return s.spawn(move || 7).expect("spawn")
fn main():
    let h = thread.scope(|s| escape(s))
    print(h.join())
"#,
        ),
        (
            "E0411",
            r#"import std.channel
fn main():
    let (tx, rx): (channel.Sender[&i32], channel.Receiver[&i32]) = channel.bounded(1)
    let x = 1
    tx.send(&x).expect("send")
"#,
        ),
        (
            "E0411",
            r#"import std.thread

fn run(s: &thread.Scope):
    let x = String.from("hello")
    let h = s.spawn(|| print(x)).expect("spawn")

fn main():
    thread.scope(|s| run(s))
"#,
        ),
        (
            "E0410",
            r#"import std.sync

fn main():
    let a = sync.Mutex.new(7)
    let g = a.lock()
    let r = &*g
    drop(g)
    print(*r)
"#,
        ),
        (
            "E0410",
            r#"import std.ffi
fn main():
    let a = ffi.CString.new("hello").expect("cstring")
    let view = a.as_c_str()
    drop(a)
    let b = ffi.CString.from_c_str(&view)
    print(b.into_string().expect("text"))
"#,
        ),
    ] {
        fs::write(&path, program).unwrap();
        let result = tep().arg("check").arg(&path).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{program}\n{stderr}");
        assert!(stderr.contains(code), "{program}\n{stderr}");
    }
}
