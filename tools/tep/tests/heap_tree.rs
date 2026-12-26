use std::{path::Path, process::Command};

#[test]
fn heap_comparison_and_drop_order_and_tree_rotations() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/runtime/heap_tree.tep");
    for args in [&["interpret"][..], &["run", "--release"]] {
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
        // Comparator calls followed by consumed IDs paired with their drops.
        assert_eq!(
            out.stdout,
            b"23\n12\n14\n24\n45\n36\n43\n64\n15\n61\n13\n51\n13\n61\n36\n106\n6\n103\n3\n101\n1\n105\n5\n104\n4\n102\n2\n"
        );
    }
}
