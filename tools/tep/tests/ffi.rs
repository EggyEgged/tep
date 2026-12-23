use std::{path::Path, process::Command};

fn success(cmd: &mut Command) -> Vec<u8> {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{cmd:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}
#[test]
fn c_abi_matrix() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ffi");
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    for (kind, ext) in [("staticlib", "a"), ("cdylib", "so")] {
        success(
            Command::new(env!("CARGO_BIN_EXE_tep"))
                .args(["build", "--release", "--emit", kind, "--out-dir"])
                .arg(d)
                .arg(fixtures.join("count.tep")),
        );
        success(
            Command::new("gcc")
                .args(["-std=c17", "-Wall", "-Werror", "-I"])
                .arg(d)
                .arg(fixtures.join("driver.c"))
                .arg(d.join(format!("count.{ext}")))
                .arg("-o")
                .arg(d.join("probe")),
        );
        success(Command::new(d.join("probe")).env("LD_LIBRARY_PATH", d));
    }
    success(
        Command::new("gcc")
            .arg("-c")
            .arg(fixtures.join("sensor.c"))
            .arg("-o")
            .arg(d.join("sensor.o")),
    );
    success(
        Command::new("ar")
            .arg("rcs")
            .arg(d.join("libsensor.a"))
            .arg(d.join("sensor.o")),
    );
    let output = success(
        Command::new(env!("CARGO_BIN_EXE_tep"))
            .env("LIBRARY_PATH", d)
            .arg("run")
            .arg(fixtures.join("sensor.tep")),
    );
    assert_eq!(output, b"5\n0\n")
}

#[test]
fn nested_c_layout_through_a_pointer() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ffi");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for profile in ["dev", "release"] {
        success(
            Command::new(env!("CARGO_BIN_EXE_tep"))
                .args([
                    "build",
                    "--profile",
                    profile,
                    "--emit",
                    "staticlib",
                    "--out-dir",
                ])
                .arg(path)
                .arg(fixtures.join("readings.tep")),
        );
        success(
            Command::new("gcc")
                .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-pedantic", "-I"])
                .arg(path)
                .arg(fixtures.join("readings.c"))
                .arg(path.join("readings.a"))
                .arg("-o")
                .arg(path.join("probe")),
        );
        success(&mut Command::new(path.join("probe")));
    }
}

#[test]
fn relink_after_native_library_changes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let src = root.join("probe.tep");
    let c = root.join("value.c");
    std::fs::write(&src, "@link(\"value\")\nextern \"C\" fn number() -> i32\nfn main():\n    unsafe:\n        print(number())").unwrap();
    for n in [7, 15] {
        std::fs::write(&c, format!("int number(void) {{ return {n}; }}")).unwrap();
        success(
            Command::new("gcc")
                .arg("-c")
                .arg(&c)
                .arg("-o")
                .arg(root.join("value.o")),
        );
        success(
            Command::new("ar")
                .arg("rcs")
                .arg(root.join("libvalue.a"))
                .arg(root.join("value.o")),
        );
        success(
            Command::new(env!("CARGO_BIN_EXE_tep"))
                .env("LIBRARY_PATH", root)
                .arg("build")
                .arg(&src),
        );
        assert_eq!(
            success(&mut Command::new(root.join("probe"))),
            format!("{n}\n").as_bytes()
        );
    }
}
