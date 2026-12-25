use std::{fs, process::Command};

#[test]
fn reflection_in_native_interpreter_and_freestanding_checks() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("reflect.tep");
    let common = r#"
import core.reflect as meta
import core.comptime

struct Position:
    x: i32
    y: i32

impl Position:
    pub const DIMS: usize = meta.fields(Position).len()

const FIELD: &str = comptime.lower("X")
const_assert(meta.contains(meta.fields(Position), FIELD), "missing x")
const_assert(Position.DIMS == 2)
"#;
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(args)
            .arg(&src)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        output.stdout
    };
    let hosted = r#"
fn main():
    print(Position.DIMS)
    print(meta.contains(meta.fields(Position), FIELD))
"#;
    fs::write(&src, format!("{common}{hosted}")).unwrap();
    assert_eq!(run(&["interpret"]), b"2\ntrue\n");
    assert_eq!(run(&["run"]), b"2\ntrue\n");
    fs::write(&src, format!("{common}\nfn main():\n    pass\n")).unwrap();
    run(&["check", "--target", "wasm32-unknown-unknown"]);
    run(&["check", "--lib", "--target", "thumbv7m-none-eabi"]);
}

#[test]
fn lookup_does_not_lint_embedded_core_locals_as_user_code() {
    let output = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args([
            "lint",
            "--deny-warnings",
            "../../examples/metaprogramming/lookup.tep",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
