use std::{path::Path, process::Command};

#[test]
fn only_immediate_yields_use_the_resume_state() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/concurrency/yield_storage.tep");
    for profile in [vec![], vec!["--release"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(["build", "--emit", "ir"])
            .args(profile)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let ir = String::from_utf8(out.stdout).unwrap();
        let poll = ir
            .split_once("@tep.__poll_result(ptr ")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(poll.matches("@tep_rt_async_yield(ptr %cx)").count(), 2);
        // The stored handle still goes through a real constructor + vtable.
        assert_eq!(poll.matches("_yield_now()").count(), 1);
        assert_eq!(poll.matches("await_cdrop_").count(), 2);
    }
}

#[test]
fn immediate_scalar_children_use_parent_storage() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/concurrency/async_frames.tep");
    for profile in [vec![], vec!["--release"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(["build", "--emit", "ir"])
            .args(profile)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let ir = String::from_utf8(out.stdout).unwrap();
        let loops = ir
            .split_once("@tep.__poll_loops(ptr ")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        for name in ["immediate", "delayed"] {
            assert!(loops.contains(&format!("@tep.__poll_{name}(ptr %l")));
            assert!(!loops.contains(&format!("@tep.{name}(")));
        }
        assert!(!loops.contains("await_cdrop_"));
        // Stored futures and owned arguments still require independent drop glue.
        let exercise = ir
            .split_once("@tep.__poll_exercise(ptr ")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(exercise.contains("@tep.delayed("));
        assert!(exercise.contains("@tep.captured("));
    }
}
