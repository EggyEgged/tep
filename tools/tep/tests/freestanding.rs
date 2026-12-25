use std::{fs, path::Path, process::Command};

fn tep() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tep"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    cmd
}
const BOARD: &str = "examples/systems/kernel/qemu.toml";
const SOURCE: &str = "examples/systems/kernel/kernel.tep";

#[test]
fn board_controls_entry_interrupt_and_memory_model() {
    let output = tep()
        .args(["build", SOURCE, "--target", BOARD, "--emit", "ir"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "target triple = \"x86_64-unknown-none-elf\"",
        "define x86_intrcc void @pit_handler",
        "noredzone section \".kernel.start\"",
        "load volatile i64",
        "store volatile i16",
        "call void @kernel_panic()",
    ] {
        assert!(ir.contains(expected), "missing {expected}");
    }
    assert!(!ir.contains("@main("));
    assert!(!ir.contains("@tep_rt_alloc"));
    let run = tep()
        .args(["run", SOURCE, "--target", BOARD])
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("emulator"));
}

#[test]
fn reject_invalid_platform_declarations() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("main.tep");
    for (code, needle) in [
        (
            "@section(\"bad section\")\nunsafe fn invalid():\n    pass",
            "expected a section",
        ),
        (
            "@section(\".boot\")\nfn invalid():\n    pass",
            "unsafe function",
        ),
        (
            "@interrupt(\"bad\")\npub unsafe fn invalid(x: i32):\n    pass",
            "interrupt",
        ),
        (
            "@interrupt(\"irq\")\npub unsafe fn a():\n    pass\n@interrupt(\"irq\")\npub unsafe fn b():\n    pass",
            "duplicate",
        ),
        ("fn main():\n    print(42)", "requires"),
    ] {
        fs::write(&src, code).unwrap();
        let out = tep()
            .args(["check", "--target", BOARD])
            .arg(&src)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{code}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(needle),
            "{out:?}"
        );
    }
}

#[test]
fn cpu_selection_is_in_the_generated_ir() {
    let output = tep()
        .args([
            "build",
            "examples/add.tep",
            "--target-cpu",
            "x86-64-v2",
            "--emit",
            "ir",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"target-cpu\"=\"x86-64-v2\""));
}
