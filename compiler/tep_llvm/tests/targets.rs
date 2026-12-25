//! Verify generated IR independently of any target sysroot or linker.
use std::{fs, process::Command};
use tep_compiler::{
    Config, Layer, check,
    target::{TARGETS, Target, lookup},
};
use tep_frontend::{Sources, parser::frontend};
use tep_llvm::{llvm_ir, llvm_ir_for};

fn checked(src: &str, target: Target, executable: bool) -> (tep_compiler::Program, Sources) {
    let mut sources = Sources::default();
    sources.add("probe.tep", src);
    let (module, errors) = frontend(&sources[0]);
    assert!(errors.is_empty(), "{errors:?}");
    let cfg = Config {
        layer: if executable { Layer::Std } else { Layer::Core },
        executable,
        ..Config::default()
    }
    .with_target(target);
    (
        check(module, cfg).unwrap_or_else(|e| panic!("{} {e:?}", target.triple)),
        sources,
    )
}

fn verify(ir: &str) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.ll");
    fs::write(&path, ir).unwrap();
    let output = Command::new("opt")
        .args(["-passes=verify", "-disable-output"])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn target_abi_bridges() {
    let src = r#"extern "C" fn transform(x: u8) -> i16

@export("apply")
pub unsafe extern "C" fn apply(x: u8, cb: fn(i16) -> i32) -> i32:
    unsafe:
        return cb(transform(x))
"#;
    for &target in TARGETS {
        let (program, sources) = checked(src, target, false);
        let ir = llvm_ir(&program, &sources).unwrap();
        verify(&ir);
        assert!(ir.contains(&format!("target datalayout = \"{}\"", target.data_layout)));
        assert!(ir.contains(&format!("target triple = \"{}\"", target.llvm_triple)));
        assert_eq!(
            ir.contains("+strict-align"),
            target.triple == "aarch64-unknown-none"
        );
        let narrow = target.os != "windows" && (target.arch != "aarch64" || target.os == "macos");
        assert_eq!(
            ir.contains("declare signext i16 @transform(i8 zeroext"),
            narrow,
            "{}",
            target.triple
        );
        assert_eq!(ir.contains("define dllexport"), target.os == "windows");
        assert_eq!(ir.contains("call signext i32 %"), target.arch == "riscv64");
        assert_eq!(
            ir.contains(r#""wasm-import-module"="env" "wasm-import-name"="transform""#),
            target.os == "unknown"
        );
    }
}

#[test]
fn pointer_sized_runtime_abi_and_owners() {
    for triple in [
        "wasm32-wasip1",
        "i686-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
    ] {
        let target = lookup(triple).unwrap();
        for src in [
            include_str!("../../../examples/growth.tep"),
            include_str!("../../../examples/capture.tep"),
            include_str!("../../../examples/slices.tep"),
            include_str!("../../../examples/dispatch.tep"),
            include_str!("../../../examples/string_ops.tep"),
        ] {
            let (program, sources) = checked(src, target, true);
            let ir = llvm_ir(&program, &sources).unwrap();
            verify(&ir);
            assert_eq!(ir.contains("@__main_argc_argv("), target.os == "wasi");
            if ir.contains("@tep_rt_buffer(") {
                let w = target.pointer_width;
                assert!(ir.contains(&format!("declare i32 @tep_rt_buffer(ptr, i{w}, i{w})")));
                assert!(ir.contains(&format!("{{ ptr, i{w}, i{w} }}")));
            }
        }
    }
}

#[test]
fn board_interrupt_abi() {
    for (triple, attr) in [
        ("x86_64-unknown-none-elf", "x86_intrcc void @tick"),
        ("thumbv7m-none-eabi", r#"alignstack(8) "interrupt"="IRQ""#),
        ("riscv64imac-unknown-none-elf", r#""interrupt"="machine""#),
    ] {
        let (program, sources) = checked(
            "@interrupt(\"tick\")\npub unsafe fn timer():\n    pass\n",
            lookup(triple).unwrap(),
            false,
        );
        let ir = llvm_ir(&program, &sources).unwrap();
        verify(&ir);
        assert!(ir.contains(attr), "{ir}");
        assert_eq!(ir.contains("noredzone"), triple.starts_with("x86_64"));
    }
}

#[test]
fn target_cpu_features_are_explicit() {
    for (triple, cpu, feature) in [
        ("aarch64-unknown-linux-gnu", "neon", "+neon"),
        ("aarch64-unknown-none", "baseline", "+strict-align"),
        ("aarch64-unknown-none", "neon", "+strict-align,+neon"),
        ("wasm32-unknown-unknown", "simd128", "+simd128"),
        ("riscv64-unknown-linux-gnu", "rv64gcv", "+v"),
    ] {
        let (program, sources) = checked(
            "import core.simd\npub fn plus(a: [i32; 4], b: [i32; 4]) -> [i32; 4]:\n    return simd.add(a, b)\n",
            lookup(triple).unwrap(),
            false,
        );
        assert!(llvm_ir_for(&program, &sources, Some("x86-64-v2"), None).is_err());
        let ir = llvm_ir_for(&program, &sources, Some(cpu), None).unwrap();
        verify(&ir);
        assert!(ir.contains("add <4 x i32>"));
        assert!(ir.contains(&format!(r#""target-features"="{feature}""#)));
    }
}

#[test]
fn saturating_vector_and_scalar_lowering() {
    let src = r#"import core.simd

pub fn add_into(dst: &mut [u8; 16], a: &[u8; 16], b: &[u8; 16]):
    *dst = simd.saturating_add(*a, *b)

pub fn subtract_into(dst: &mut [i16; 8], a: &[i16; 8], b: &[i16; 8]):
    *dst = simd.saturating_sub(*a, *b)
"#;
    for (triple, cpu) in [
        ("aarch64-unknown-linux-gnu", "neon"),
        ("wasm32-unknown-unknown", "simd128"),
    ] {
        let (mut program, sources) = checked(src, lookup(triple).unwrap(), false);
        let ir = llvm_ir_for(&program, &sources, Some(cpu), None).unwrap();
        verify(&ir);
        assert!(ir.contains("@llvm.uadd.sat.v16i8"));
        assert!(ir.contains("@llvm.ssub.sat.v8i16"));
        program.world.config.cfg.insert("simd_scalar".into());
        let scalar = llvm_ir(&program, &sources).unwrap();
        verify(&scalar);
        assert!(scalar.contains("@llvm.uadd.sat.i8"));
        assert!(scalar.contains("@llvm.ssub.sat.i16"));
        assert!(!scalar.contains("@llvm.ssub.sat.v"));
    }
}

#[test]
fn riscv_runtime_extends_c_int_in_both_directions() {
    let (program, sources) = checked(
        "import std.fs\nfn main():\n    print(fs.read_text(\"data\").is_ok())\n",
        lookup("riscv64-unknown-linux-gnu").unwrap(),
        true,
    );
    let ir = llvm_ir(&program, &sources).unwrap();
    verify(&ir);
    assert!(ir.contains("declare signext i32 @tep_rt_read_text(ptr, i64, ptr)"));
    assert!(ir.contains("call signext i32 @tep_rt_read_text("));
    assert!(ir.contains("declare void @tep_rt_text(i32 signext, ptr, i64)"));
}
