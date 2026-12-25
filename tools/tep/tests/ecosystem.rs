use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
fn tep(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tep"));
    cmd.current_dir(root)
        .env("TEP_HOME", root.join("home"))
        .env("XDG_CACHE_HOME", root.join("cache"));
    cmd
}
fn run(root: &Path, args: &[&str], ok: bool) -> Output {
    let result = tep(root).args(args).output().unwrap();
    assert_eq!(
        result.status.success(),
        ok,
        "{args:?}\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    result
}
#[test]
fn repl_preserves_moves_and_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(
        d.join("api.tep"),
        "fn square(n: i32) -> i32:\n    return n * n\n",
    )
    .unwrap();
    let mut child = tep(d)
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"let x = 10
x * 5
:type x
:load api.tep
square(12)
fn add(a: i32, b: i32) -> i32:
    return a + b

add(3, 4)
let s = String.from("saved")
let moved = s
print(s)
print(moved)
:reset
print(x)
:quit
"#,
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && err.contains("moved") && err.contains("'x'"),
        "{err}"
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "50\ni32\n144\n7\nsaved\n"
    );
}
#[test]
fn isolated_toolchain_and_rollback() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let launcher = d
        .join("home/bin")
        .join(format!("tep{}", std::env::consts::EXE_SUFFIX));
    let version = env!("CARGO_PKG_VERSION");
    run(d, &["toolchain", "install", version], true);
    run(d, &["toolchain", "install", "experimental"], true);
    run(d, &["toolchain", "use", "experimental"], true);
    run(d, &["toolchain", "rollback"], true);
    assert_eq!(
        fs::read_to_string(d.join("home/toolchains/default")).unwrap(),
        version
    );
    run(d, &["toolchain", "use", "experimental", "--project"], true);
    assert!(
        Command::new(&launcher)
            .current_dir(d)
            .arg("version")
            .output()
            .unwrap()
            .status
            .success()
    );
    run(d, &["toolchain", "verify"], true);
    fs::create_dir_all(d.join("docs/guide")).unwrap();
    fs::write(d.join("docs/guide/start.md"), "Begin").unwrap();
    let add = ["component", "add", "docs", "--from", "docs"];
    run(d, &add, true);
    assert!(
        String::from_utf8(run(d, &["component", "list"], true).stdout)
            .unwrap()
            .contains("docs installed")
    );
    let page = d.join("home/components/docs/guide/start.md");
    fs::remove_file(&page).unwrap();
    run(d, &["toolchain", "verify"], false);
    run(d, &add, true);
    run(d, &["toolchain", "verify"], true);
    fs::write(&page, "edited").unwrap();
    run(d, &["toolchain", "verify"], false);
    fs::write(&page, "Begin").unwrap();
    run(d, &["component", "remove", "docs"], true);
    assert!(!d.join("home/components/docs").exists());
    run(d, &["toolchain", "use", "../invalid"], false);
    run(d, &["toolchain", "remove", version], false);
    run(d, &["toolchain", "remove", "experimental"], true);
    assert!(
        !Command::new(&launcher)
            .current_dir(d)
            .arg("version")
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::write(d.join("home/keep"), "user").unwrap();
    run(d, &["toolchain", "uninstall"], true);
    assert!(!launcher.exists());
    assert!(d.join("home/keep").exists());
}
#[test]
fn test_outcomes_snapshots_timeouts_and_coverage() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let example = r#"fn start() -> i32:
    return 3

@fixture("start")
@cases("-2,1")
test "cases":
    assert(sample < fixture)

@property("42")
test "generated":
    assert(sample + 1 > sample)

@should_panic
test "panics":
    panic("ok")

@snapshot
test "example":
    print("golden")
"#;
    fs::write(d.join("suite.tep"), example).unwrap();
    let out = run(
        d,
        &[
            "test",
            "suite.tep",
            "--coverage",
            "--update-snapshots",
            "-j",
            "2",
            "--message-format",
            "json",
        ],
        true,
    );
    let rows: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.last().unwrap()["passed"], 5);
    assert!(rows.iter().any(|r| r["functions"]["covered"] == 1));
    fs::write(d.join("suite.tep"), example.replace("golden", "new")).unwrap();
    run(d, &["test", "suite.tep", "--filter", "example"], false);
    fs::write(
        d.join("timeout.tep"),
        "@should_fail\ntest \"stuck\":\n    while true:\n        pass\n",
    )
    .unwrap();
    let out = run(d, &["test", "timeout.tep", "--timeout", "1"], false);
    assert!(String::from_utf8_lossy(&out.stderr).contains("time limit"));
}
#[test]
fn templates_reproducibility_and_benchmarks() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut builds = vec![];
    for name in ["first", "second"] {
        fs::create_dir(d.join(name)).unwrap();
        let base = d.join(name);
        run(&base, &["new", "app", "--template", "workspace"], true);
        let root = base.join("app");
        run(
            &root,
            &[
                "build",
                "--workspace",
                "--timings",
                "--reproducible",
                "-j",
                "2",
            ],
            true,
        );
        let path = root
            .join("build/app")
            .join(tep_llvm::HOST)
            .join("dev/bin/app");
        builds.push(fs::read(path).unwrap());
        run(&root, &["doc", "--versioned", "-p", "app"], true);
        let html = fs::read_to_string(root.join("build/app/doc/0.1.0/index.html")).unwrap();
        assert!(html.contains("deps/math-0.1.0.html"));
    }
    assert_eq!(blake3::hash(&builds[0]), blake3::hash(&builds[1]));
    let args = [
        "bench",
        "-p",
        "app",
        "--samples",
        "2",
        "--warmup",
        "1",
        "--message-format",
        "json",
    ];
    let root = d.join("first/app");
    run(&root, &args, true);
    let result = run(&root, &args, true);
    let info: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(info["previous_median_ms"].is_number() && info["change_percent"].is_number());
}
