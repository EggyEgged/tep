use std::{path::Path, process::Command};

#[test]
fn local_format_proof_and_scalar_edges() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/runtime/format_storage.tep");
    let tep = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(args)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let oracle = tep(&["interpret"]);
    assert_eq!(
        oracle,
        format!(
            "{}|{}|{}|🐍|false\n112\n1\n2\n1:2\n{} trueλlabel-7\n128\n[0]\n[1]\n[2]\n[3]\n2:ok\n999:ok\n6\n19\n",
            i64::MIN,
            u128::MAX,
            i128::MIN,
            i64::MIN
        )
    );
    for args in [&["run"][..], &["run", "--release"]] {
        assert_eq!(tep(args), oracle);
    }
    let ir = tep(&["build", "--emit", "ir", "--release"]);
    let body = |name: &str| {
        ir.split("\ndefine ")
            .find(|s| s.lines().next().unwrap().contains(&format!("@tep.{name}(")))
            .unwrap()
            .split_once("\n}")
            .unwrap()
            .0
    };
    assert!(body("bounded").contains("@tep_rt_decimal("));
    assert!(!body("bounded").contains("@tep_rt_buffer("));
    assert!(!body("bounded").contains("@tep.drop."));
    for name in ["escaping", "observed", "variable"] {
        assert!(body(name).contains("@tep_rt_buffer("), "{name}");
    }
    assert!(!ir.contains("@llvm.trunc."));
}
