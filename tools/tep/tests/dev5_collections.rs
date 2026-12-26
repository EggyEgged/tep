use std::{path::Path, process::Command};

#[test]
fn collection_specializations_preserve_ownership_and_order() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/runtime/dev5_collections.tep");
    for args in [
        &["interpret"][..],
        &["run", "--release"],
        &["build", "--release", "--emit", "ir"],
    ] {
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
        if args[0] == "build" {
            let ir = String::from_utf8(out.stdout).unwrap();
            for width in [8, 16, 32, 64] {
                assert!(ir.contains(&format!("call void @tep_rt_sort{width}(")));
            }
            assert!(ir.contains("call void @tep_rt_dedup8("));
            assert!(ir.contains("call void @llvm.memset.p0."));
        }
    }
}
