use std::{env, path::PathBuf, process::Command};
fn main() {
    let src = "../../runtime/host.c";
    println!("cargo:rerun-if-changed={src}");
    println!("cargo:rerun-if-changed=../../runtime");
    println!("cargo:rerun-if-env-changed=TEP_CLANG");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("host.o");
    let status = Command::new(env::var_os("TEP_CLANG").unwrap_or_else(|| "clang".into()))
        .args([
            "-std=c17",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-O2",
            "-pthread",
            "-fPIC",
            "-ffunction-sections",
            "-fdata-sections",
            "-c",
            src,
            "-o",
        ])
        .arg(out)
        .status()
        .expect("Clang is required to build the hosted primitives");
    assert!(status.success(), "could not compile runtime/host.c");
}
