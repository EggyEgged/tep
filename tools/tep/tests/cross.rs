//! End-to-end driver checks. No cross libc, network, or user registrations.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn tep(dir: &Path, args: &[&str], success: bool) -> Output {
    let result = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(args)
        .current_dir(dir)
        .env("TEP_HOME", dir.join("home"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .output()
        .unwrap();
    assert_eq!(result.status.success(), success, "{args:?}: {result:?}");
    result
}
const WASM: &str = "wasm32-unknown-unknown";
const ARM: &str = "aarch64-unknown-linux-gnu";

#[test]
fn local_registration_and_errors() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let list = tep(dir, &["target", "list"], true);
    let text = String::from_utf8(list.stdout).unwrap();
    for t in tep_compiler::target::TARGETS {
        assert!(text.contains(t.triple));
    }
    let info = tep(dir, &["target", "info", WASM], true);
    assert!(String::from_utf8_lossy(&info.stdout).contains("pointer width 32"));
    tep(dir, &["target", "add", WASM], true);
    let list = tep(dir, &["target", "list"], true);
    assert!(String::from_utf8_lossy(&list.stdout).contains("wasm32-unknown-unknown (registered)"));
    tep(dir, &["target", "remove", WASM], true);
    tep(dir, &["target", "remove", WASM], false);
    let invalid = tep(dir, &["target", "info", "bad-target"], false);
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("tep target list"));
    let bad = tep(
        dir,
        &[
            "target",
            "add",
            ARM,
            "--linker",
            "missing-compiler-for-abi-test",
        ],
        false,
    );
    assert!(String::from_utf8_lossy(&bad.stderr).contains("cannot compile"));
    assert!(!dir.join(format!("home/targets/{ARM}.toml")).exists());
    fs::write(dir.join("main.tep"), "fn main():\n    print(1)\n").unwrap();
    let out = tep(dir, &["check", "main.tep", "--target", WASM], false);
    assert!(String::from_utf8_lossy(&out.stderr).contains("E0622"));
    tep(
        dir,
        &[
            "check",
            "main.tep",
            "--target",
            ARM,
            "--target-cpu",
            "simd128",
        ],
        false,
    );
}

#[test]
fn conditional_graph_and_multitarget_cache() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    tep(dir, &["new", "example"], true);
    tep(dir, &["new", "math", "--lib"], true);
    let pkg = dir.join("example");
    let manifest = pkg.join("tep.toml");
    let mut text = fs::read_to_string(&manifest).unwrap();
    text.push_str(
        r#"
[build]
target = "aarch64-unknown-linux-gnu"
[target.aarch64-unknown-linux-gnu]
cpu = "neon"
cfg = ["custom"]
profile = "size"
[target.aarch64-unknown-linux-gnu.dependencies]
math = {path = "../math"}
[target.wasm32-wasip1.dependencies]
unavailable = {path = "../absent"}
"#,
    );
    fs::write(&manifest, text).unwrap();
    fs::write(
        pkg.join("src/main.tep"),
        r#"@cfg("custom")
import math

@cfg("custom")
pub fn answer() -> i32:
    return math.square(4)

@cfg_not("custom")
pub fn other() -> i32:
    return 8

fn main():
    print(size_of(usize))
"#,
    )
    .unwrap();
    let x86 = "i686-unknown-linux-gnu";
    let build = [
        "build", "--target", ARM, "--target", x86, "--emit", "obj", "-v",
    ];
    tep(&pkg, &build, true);
    let path = |t: &str, profile: &str| pkg.join(format!("build/{t}/{profile}/bin/example.o"));
    let arm = path(ARM, "size");
    let small = path(x86, "dev");
    for (file, arch) in [(&arm, 183), (&small, 3)] {
        let data = fs::read(file).unwrap();
        assert_eq!(&data[..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([data[18], data[19]]), arch);
    }
    assert_eq!(
        String::from_utf8_lossy(&tep(&pkg, &build, true).stderr)
            .matches("Fresh")
            .count(),
        2
    );
    tep(&pkg, &["doc", "--frozen"], true);
    let docs = fs::read_to_string(pkg.join(format!("build/{ARM}/doc/index.html"))).unwrap();
    assert!(docs.contains("answer") && !docs.contains("other()"));
    let xs = tep(&pkg, &["tree", "--target", x86, "--frozen"], true);
    assert!(!String::from_utf8_lossy(&xs.stdout).contains("math"));
    let changed = dir.join("math/src/lib.tep");
    fs::write(
        changed,
        "pub fn square(n: i32) -> i32:\n    return n * n + 1\n",
    )
    .unwrap();
    let out = tep(&pkg, &build, true);
    let messages = String::from_utf8_lossy(&out.stderr);
    assert!(
        messages.contains(&format!("Built {}", arm.display()))
            && messages.contains(&format!("Fresh {}", small.display())),
        "{messages}"
    );
    let out = tep(
        &pkg,
        &["build", "--emit", "obj", "--target-cpu", "baseline", "-v"],
        true,
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("Built"));
    let no_dep = tep(&pkg, &["check", "--target", "wasm32-wasip1"], false);
    assert!(String::from_utf8_lossy(&no_dep.stderr).contains("unavailable"));
}

#[test]
fn browser_module_and_bindings_have_receipts() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    fs::write(
        d.join("sample.tep"),
        r#"
@export("add")
pub extern "C" fn add(a: i32, b: i32) -> i32:
    return a + b
"#,
    )
    .unwrap();
    let args = ["build", "--target", WASM, "sample.tep", "--out-dir", "out"];
    tep(d, &args, true);
    assert!(
        fs::read(d.join("out/sample.wasm"))
            .unwrap()
            .starts_with(b"\0asm")
    );
    let js = d.join("out/sample.mjs");
    assert!(fs::read_to_string(&js).unwrap().contains("\"add\""));
    fs::write(&js, "my change").unwrap();
    tep(d, &args, false);
    assert_eq!(fs::read_to_string(&js).unwrap(), "my change");
}
