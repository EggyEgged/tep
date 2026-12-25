use std::{env, path::PathBuf, process::Command};
fn main() {
    let target = env::var("TARGET").unwrap();
    let host = if target == "x86_64-unknown-linux-gnu" {
        "x86_64-pc-linux-gnu"
    } else {
        &target
    };
    println!("cargo:rustc-env=TEP_HOST={host}");
    let src = "../../runtime/host.c";
    println!("cargo:rerun-if-changed={src}");
    println!("cargo:rerun-if-changed=../../runtime");
    println!("cargo:rerun-if-env-changed=TEP_CLANG");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("host.o");
    let mut embedded = String::from("pub const RUNTIME: &[(&str, &[u8])] = &[\n");
    let mut files: Vec<_> = std::fs::read_dir("../../runtime")
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        if !matches!(
            file.extension().and_then(|s| s.to_str()),
            Some("c" | "inc" | "h")
        ) {
            continue;
        }
        let name = file.file_name().unwrap();
        embedded.push_str(&format!(
            "({name:?},include_bytes!({:?})),\n",
            file.canonicalize().unwrap()
        ));
    }
    embedded.push_str("];");
    std::fs::write(out.with_file_name("runtime.rs"), embedded).unwrap();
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
