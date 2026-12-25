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

#[test]
fn c_callback_function_pointers() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();

    // 1. Tep -> C callback and C -> Tep callback pointer invocation.
    let cb_c = d.join("cb.c");
    std::fs::write(
        &cb_c,
        r#"
#include <stdint.h>
static int32_t add_ten(int32_t x) { return x + 10; }
int32_t apply_twice(int32_t (*cb)(int32_t), int32_t x) {
    return cb(cb(x));
}
int32_t (*get_adder(void))(int32_t) {
    return add_ten;
}
"#,
    )
    .unwrap();
    success(
        Command::new("gcc")
            .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-c"])
            .arg(&cb_c)
            .arg("-o")
            .arg(d.join("cb.o")),
    );
    success(
        Command::new("ar")
            .arg("rcs")
            .arg(d.join("libcb.a"))
            .arg(d.join("cb.o")),
    );
    let app = d.join("app.tep");
    std::fs::write(
        &app,
        r#"
@link("cb")
extern "C" fn apply_twice(cb: fn(i32) -> i32, x: i32) -> i32

@link("cb")
extern "C" fn get_adder() -> fn(i32) -> i32

fn step(x: i32) -> i32:
    return x * 2 + 1

fn main():
    unsafe:
        print(apply_twice(step, 3))
        let adder = get_adder()
        print(adder(32))
"#,
    )
    .unwrap();
    let out = success(
        Command::new(env!("CARGO_BIN_EXE_tep"))
            .env("LIBRARY_PATH", d)
            .arg("run")
            .arg(&app),
    );
    assert_eq!(out, b"15\n42\n");

    // 2. Generated C header with callback parameters & return type compiles cleanly with GCC.
    let lib_src = d.join("export_cb.tep");
    std::fs::write(
        &lib_src,
        r#"
@export("run_cb")
pub extern "C" fn run_cb(cb: fn(i32) -> i32, x: i32) -> i32:
    return cb(x)

@export("select_cb")
pub extern "C" fn select_cb(cb: fn(i32) -> i32) -> fn(i32) -> i32:
    return cb
"#,
    )
    .unwrap();
    success(
        Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(["build", "--release", "--emit", "staticlib", "--out-dir"])
            .arg(d)
            .arg(&lib_src),
    );
    let driver = d.join("cb_driver.c");
    std::fs::write(
        &driver,
        r#"
#include <assert.h>
#include <stdint.h>
#include "export_cb.h"
static int32_t triple(int32_t x) { return x * 3; }
int main(void) {
    assert(run_cb(triple, 7) == 21);
    int32_t (*fn)(int32_t) = select_cb(triple);
    assert(fn(9) == 27);
    return 0;
}
"#,
    )
    .unwrap();
    success(
        Command::new("gcc")
            .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-pedantic", "-I"])
            .arg(d)
            .arg(&driver)
            .arg(d.join("export_cb.a"))
            .arg("-o")
            .arg(d.join("cb_probe")),
    );
    success(&mut Command::new(d.join("cb_probe")));
}

#[test]
fn independent_systems_layout_probe() {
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
                .arg(fixtures.join("representation.tep")),
        );
        success(
            Command::new("gcc")
                .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-pedantic", "-I"])
                .arg(path)
                .arg(fixtures.join("representation.c"))
                .arg(path.join("representation.a"))
                .arg("-o")
                .arg(path.join("probe")),
        );
        success(&mut Command::new(path.join("probe")));
    }
}

#[test]
fn representation_oracle_and_native() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/systems/layout.tep");
    for args in [&["interpret"][..], &["run"], &["run", "--release"]] {
        let output = success(Command::new(env!("CARGO_BIN_EXE_tep")).args(args).arg(&src));
        assert_eq!(
            output,
            b"514\n1\n5\n16\n1065353216\n1065353225\n5\n1\n101\n4294967301\n3\n"
        );
    }
}

#[test]
fn opaque_sink_callbacks_and_variadic_promotions() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/systems/native");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for profile in ["dev", "release"] {
        for (kind, ext) in [("staticlib", "a"), ("cdylib", "so")] {
            success(
                Command::new(env!("CARGO_BIN_EXE_tep"))
                    .args(["build", "--profile", profile, "--emit", kind, "--out-dir"])
                    .arg(path)
                    .arg(fixtures.join("transform.tep")),
            );
            let header = std::fs::read_to_string(path.join("transform.h")).unwrap();
            assert!(header.contains("struct Sink;"));
            assert!(!header.contains("struct Sink {"));
            success(
                Command::new("gcc")
                    .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-pedantic", "-I"])
                    .arg(path)
                    .arg(fixtures.join("driver.c"))
                    .arg(path.join(format!("transform.{ext}")))
                    .arg("-o")
                    .arg(path.join("probe")),
            );
            let stdout = success(Command::new(path.join("probe")).arg("Native bytes!"));
            assert_eq!(stdout, b"NATIVE BYTES!\nstatus=0 bytes=13 weight=1.5\n");
        }
    }
}
