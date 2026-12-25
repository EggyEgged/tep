use std::{fs, process::Command};

const WORKERS: &str = include_str!("../../../tests/concurrency/scoped_reborrow.tep");

#[test]
fn scoped_reborrows_join_and_release_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nested.tep");
    fs::write(&file, WORKERS).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("run")
        .arg(file)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn scoped_reborrows_preserve_both_parent_and_slot() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.tep");
    for (at, replacement, code) in [
        ("assert(worker", "**slot += 1\n    assert(worker", "E0410"),
        ("assert(worker", "*value += 1\n    assert(worker", "E0410"),
        ("assert(second", "*value += 1\n    assert(second", "E0410"),
        ("assert(third", "**slot += 1\n    assert(third", "E0410"),
        (
            "var inner = &mut * value",
            "var local = 4\n    var inner = &mut local",
            "E0411",
        ),
        ("let slot = &mut inner", "let slot = &inner", "E0402"),
        ("increment(r)", "increment(*slot)", "E0411"),
    ] {
        assert!(WORKERS.contains(at));
        fs::write(&file, WORKERS.replace(at, replacement)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .arg("check")
            .arg(&file)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{replacement}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(code),
            "{replacement}: {out:?}"
        );
    }
}
