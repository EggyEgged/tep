//! Native options, product receipts and the development linker shortcut.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn build(dir: &Path, args: &[&str], success: bool) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_tep"))
        .current_dir(dir)
        .env("TEP_HOME", dir.join("home"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .args(["build", "main.tep", "-v", "-o", "product"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.success(), success, "{args:?}: {output:?}");
    output
}

const PROGRAM: &str = r#"import std.env

fn main():
    let args = env.args().expect("UTF-8")
    var values: Vec[usize] = []
    for i in 0..args.len():
        values.push(args[i].len())
    print(values[1])
"#;

fn run(dir: &Path, arg: &str) {
    let output = Command::new(dir.join("product"))
        .env("LLVM_PROFILE_FILE", dir.join("train.profraw"))
        .arg(arg)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, format!("{}\n", arg.len()).as_bytes());
}

#[test]
fn release_options_and_invalid_combinations() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("main.tep"), PROGRAM).unwrap();
    for level in ["2", "3", "2"] {
        let output = build(dir, &["--release", "--opt-level", level], true);
        assert!(String::from_utf8_lossy(&output.stderr).contains("Built "));
        run(dir, "hello");
    }
    let product = dir.join("product");
    let original = fs::read(&product).unwrap();
    for args in [
        &["--opt-level", "2"][..],
        &["--release", "--opt-level", "1"],
        &["--release", "--lto", "full", "--emit", "obj"],
        &["--release", "--pgo-use", "missing.profdata"],
        &["--release", "--pgo-generate", "--pgo-use", "file"],
        &["--release", "--lto", "full", "--target-cpu", "native"],
        &[
            "--release",
            "--target-cpu",
            "native",
            "--target",
            "wasm32-wasip1",
        ],
        &["--release", "--pgo-generate", "--linker", "cc"],
        &["--release", "--lto", "thin", "--target", "wasm32-wasip1"],
    ] {
        build(dir, args, false);
        assert_eq!(fs::read(&product).unwrap(), original);
    }
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn native_and_lto_always_rebuild() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("main.tep"), PROGRAM).unwrap();
    for mode in [
        ["--target-cpu", "native"],
        ["--target-cpu", "native"],
        ["--lto", "thin"],
        ["--lto", "full"],
    ] {
        if mode[0] == "--lto" && tep_llvm::find("ld.lld").is_none() {
            continue;
        }
        let output = build(dir, &["--release", mode[0], mode[1]], true);
        assert!(String::from_utf8_lossy(&output.stderr).contains("Built "));
        run(dir, "coöperate");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn profile_roundtrip_and_replaced_profile() {
    if tep_llvm::find("llvm-profdata").is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("main.tep"), PROGRAM).unwrap();
    build(dir, &["--release", "--pgo-generate"], true);
    run(dir, "train");
    let status = Command::new("llvm-profdata")
        .current_dir(dir)
        .args(["merge", "train.profraw", "-o", "data.profdata"])
        .status()
        .unwrap();
    assert!(status.success());
    let use_profile = &["--release", "--pgo-use", "data.profdata"];
    build(dir, use_profile, true);
    run(dir, "held-out values");
    let original = fs::read(dir.join("product")).unwrap();
    fs::write(dir.join("data.profdata"), b"invalid").unwrap();
    build(dir, use_profile, false);
    assert_eq!(original, fs::read(dir.join("product")).unwrap());
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn development_link_matches_clang() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("main.tep"), PROGRAM).unwrap();
    build(dir, &[], true);
    let baseline = Command::new(env!("CARGO_BIN_EXE_tep"))
        .current_dir(dir)
        .env("TEP_HOME", dir.join("home"))
        .env("TEP_CLANG", tep_llvm::clang().get_program())
        .args(["build", "main.tep", "-o", "ordinary"])
        .output()
        .unwrap();
    assert!(baseline.status.success(), "{baseline:?}");
    assert_eq!(
        fs::read(dir.join("product")).unwrap(),
        fs::read(dir.join("ordinary")).unwrap()
    );
    run(dir, "dev");
}

#[path = "../src/link_plan.rs"]
mod link_plan;

#[test]
fn refuse_unknown_linker_inputs() {
    let trace =
        r#" "/usr/bin/ld" "-o" "program" "--gc-sections" "module.o" "runtime.o" "/usr/lib/crt1.o""#;
    let mut inputs = vec!["/usr/lib/crt1.o".to_string()];
    assert!(link_plan::parse(trace, &mut inputs).is_some());
    for bad in [
        trace.replace("ld", "ld.lld"),
        trace.replace("/usr/lib/crt1.o", "/other/crt1.o"),
        trace.replace("runtime.o", "unrecognized.o"),
        trace.replace("program", "module.o"),
        trace.replace("--gc-sections", "@response"),
        format!("{trace}\n{trace}"),
        format!("Configuration file: custom.cfg\n{trace}"),
    ] {
        assert!(link_plan::parse(&bad, &mut inputs).is_none());
    }
}

#[test]
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
fn release_object_keeps_range_proofs_and_source_locations() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/v09/dev3/reduction/sum.tep");
    fs::copy(src, dir.join("main.tep")).unwrap();
    build(dir, &["--release", "--lib", "--emit", "obj"], true);
    let obj = dir.join("product");
    let dwarf = Command::new("llvm-dwarfdump")
        .arg("--verify")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(dwarf.status.success(), "{dwarf:?}");
    let lines = Command::new("llvm-dwarfdump")
        .arg("--debug-line")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&lines.stdout).contains("main.tep"));
    // Inspect the actual object generated by the host driver. Comparing only
    // exported IR would miss a fast path suppressed by DWARF emission.
    let disassembly = Command::new("llvm-objdump")
        .arg("--disassemble-symbols=wide_sum")
        .arg(obj)
        .output()
        .unwrap();
    let asm = String::from_utf8_lossy(&disassembly.stdout);
    assert!(
        disassembly.status.success() && asm.contains("paddq"),
        "{asm}"
    );
}
