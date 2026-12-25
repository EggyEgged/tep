use tep_compiler::{
    Config, Layer, Program, check,
    interpreter::interpret,
    target::{TARGETS, Target, lookup},
    types::{Environment, Ty},
};
use tep_frontend::{Diagnostic, Source, Span, parser::frontend};

fn target(name: &str) -> Target {
    lookup(name).unwrap()
}

fn compile(src: &str, t: Target) -> Result<Program, Diagnostic> {
    let (module, errors) = frontend(&Source::new(0, "fixture.tep", src));
    assert!(errors.is_empty(), "{errors:?}");
    let cfg = Config {
        layer: if t.os == "none" {
            Layer::Core
        } else {
            Layer::Std
        },
        executable: false,
        ..Config::default()
    }
    .with_target(t);
    check(module, cfg).map_err(|mut ds| ds.remove(0))
}

#[test]
fn target_metadata_and_configuration_are_isolated() {
    let mut seen = std::collections::BTreeSet::new();
    for &t in TARGETS {
        assert!(seen.insert(t.triple));
        assert_eq!(lookup(t.triple), Some(t));
        let mut config = Config::default().with_target(t);
        config.cfg.insert("target_os=invalid".into());
        assert!(!config.flag("target_os=invalid"));
        assert_eq!(config.freestanding, t.os == "none");
        assert!(config.flag(&format!("target_arch={}", t.arch)));
        assert!(config.flag(&format!("target_abi={}", t.abi)));
        assert!(config.flag(&format!("target_env={}", t.env)));
        assert!(config.flag(&format!("target_triple={}", t.triple)));
        assert_eq!(
            config.flag("target_endian=little"),
            t.data_layout.starts_with("e-")
        );
        assert!(!config.flag("target_endian=big"));
        assert_eq!(config.flag("target_has_atomic=ptr"), t.arch != "wasm32");
        assert_eq!(config.flag("target_has_atomic=64"), t.max_atomic == 64);
    }
    let wasm = Config::default().with_target(target("wasm32-unknown-unknown"));
    assert!(!wasm.flag("target_feature=simd128"));
    assert!(
        wasm.clone()
            .with_cpu(Some("simd128"))
            .unwrap()
            .flag("target_feature=simd128")
    );
    assert!(wasm.with_cpu(Some("x86-64-v2")).is_err());
    assert!(lookup("made-up").is_none());
}

#[test]
fn aggregate_layouts_follow_data_model_and_scalar_alignment() {
    let src = r#"
struct Header:
    byte: u8
    payload: u64
    len: usize
enum State:
    Empty
    Ready(usize)
const_assert(size_of(State) == 2 * size_of(usize))
const_assert(size_of(usize) == size_of(isize))
const_assert(cfg("target_endian=little"))
"#;
    for &t in TARGETS {
        let program = compile(src, t).unwrap();
        let layout = |ty| program.world.layout(&ty, Span::default()).unwrap();
        let word = if matches!(t.arch, "arm" | "wasm32" | "x86") {
            4
        } else {
            8
        };
        let header = layout(Ty::adt("Header", vec![]));
        let expected = if t.arch == "x86" { 4 } else { 8 };
        assert_eq!(header.align, expected);
        assert_eq!(header.offsets, [0, expected, expected + 8]);
        assert_eq!(header.size, if expected == 4 { 16 } else { 24 });
        assert_eq!(layout(Ty::Float(64)).align, expected);
        assert_eq!(
            layout(Ty::primitive("u128").unwrap()).align,
            if t.arch == "arm" { 8 } else { 16 }
        );
        let function = Ty::Fn(vec![Ty::U8], Box::new(Ty::I32));
        let closure = Ty::Closure(Box::new(Environment {
            symbol: "test".into(),
            signature: function.clone(),
            fields: vec![Ty::U8, Ty::USIZE],
            modes: vec![],
            moved: false,
        }));
        let dyn_trait = Ty::Dyn("Trait".into());
        for ty in [
            Ty::USIZE,
            Ty::U8.reference(false),
            Ty::Raw(true, Box::new(Ty::U8)),
            function,
        ] {
            assert_eq!(layout(ty).size, word);
        }
        for ty in [
            Ty::text(),
            Ty::Slice(Box::new(Ty::U8)).reference(false),
            Ty::adt("Box", vec![dyn_trait.clone()]),
            dyn_trait.reference(true),
            closure,
        ] {
            assert_eq!(layout(ty).size, word * 2);
        }
        for ty in [Ty::string(), Ty::vector(Ty::U8)] {
            assert_eq!(layout(ty).size, word * 3);
        }
    }
}

#[test]
fn integer_literals_offsets_and_oracle_conversions() {
    let narrow = target("i686-unknown-linux-gnu");
    let wide = target("aarch64-unknown-linux-gnu");
    for invalid in [
        "const N: usize = 4294967296",
        "const N: isize = -2147483649",
        "const N: usize = 4294967295 + 1",
        "type Row = [u64; 16777216]\ntype Array = [Row; 16]\nconst S: usize = size_of(Array)",
    ] {
        assert_eq!(compile(invalid, narrow).unwrap_err().code, "E0301");
        compile(invalid, wide).unwrap();
    }
    let src = r#"
import core.bytes
fn main():
    let x: isize = -11
    let n: u64 = 4294967296
    assert(i64.from(x) == -11)
    assert(usize.try_from(n).is_err() == cfg("target_pointer_width=32"))
    assert(isize.MAX.checked_add(1).is_none())
    assert(isize.MIN.saturating_sub(1) == isize.MIN)
    assert(usize.MAX.wrapping_add(1) == 0)
    assert(u64.from(usize.MAX) == n - 1 or size_of(usize) == 8)
    let word: usize = 1
    assert(bytes.to_le(word) == 1)
    assert(bytes.to_be(word) == (usize.MAX / 255 - (usize.MAX / 255 >> 8)))
"#;
    for t in [narrow, wide] {
        interpret(&compile(src, t).unwrap(), 10000).unwrap();
    }
}

#[test]
fn ownership_is_checked_before_target_emission() {
    let bad = "fn main():\n    let a = String.from(\"moved\")\n    let b = a\n    print(a)";
    for t in [
        "x86_64-pc-windows-gnu",
        "wasm32-wasip1",
        "aarch64-unknown-linux-gnu",
    ] {
        let err = compile(bad, target(t)).unwrap_err();
        assert!(err.code.starts_with("E04"), "{err:?}");
        let p = compile(include_str!("../../../examples/growth.tep"), target(t)).unwrap();
        let result = interpret(&p, 100000).unwrap();
        assert!(result.allocations > 0);
        assert_eq!(result.allocations, result.frees);
    }
}

#[test]
fn target_specific_assembly_and_features() {
    let x86 = target("x86_64-pc-linux-gnu");
    let arm = target("aarch64-unknown-linux-gnu");
    let wasm = target("wasm32-unknown-unknown");
    let cpuid = "import core.arch.x86_64\nfn main():\n    assert(x86_64.has(\"sse2\"))";
    let asm = "import core.arch\nfn main():\n    unsafe:\n        arch.asm(\"cpuid\", \"\")";
    for probe in [cpuid, asm] {
        compile(probe, x86).unwrap();
        for t in [wasm, arm] {
            assert_eq!(compile(probe, t).unwrap_err().code, "E0620");
        }
    }
    let arm_code = r#"
import core.arch
fn main():
    assert(arch.has("neon"))
    unsafe:
        arch.asm("dmb ish", "")
"#;
    compile(arm_code, arm).unwrap();
    assert_eq!(compile(arm_code, x86).unwrap_err().code, "E0620");
    let bad = "@interrupt(\"irq\")\npub unsafe fn handler():\n    pass";
    assert_eq!(
        compile(bad, target("aarch64-unknown-none"))
            .unwrap_err()
            .code,
        "E0611"
    );
}

#[test]
fn browser_capabilities_follow_calls_vtables_and_drops() {
    let browser = target("wasm32-unknown-unknown");
    let wasi = target("wasm32-wasip1");
    let src = r#"
fn helper():
    print(1)

@export("entry")
pub extern "C" fn entry():
    pass
"#;
    let exports = compile(src, browser).unwrap();
    let no_main = interpret(&exports, 1000).unwrap_err();
    assert!(no_main.message.contains("main"));
    for program in [
        src.replace("pass", "helper()"),
        src.replace("pass", "let f = helper\n    f()"),
        "struct A:\n    x: i32\nimpl Drop for A:\n    fn drop(&mut self):\n        print(self.x)\nfn main():\n    let a = A(x=1)".into(),
        include_str!("../../../examples/dispatch.tep").to_owned(),
    ] {
        let err = compile(&program, browser).unwrap_err();
        assert_eq!(err.code, "E0622");
        assert!(err.message.contains("console"), "{err:?}");
        compile(&program, wasi).unwrap();
    }
    let fs = "import std.fs\nfn main():\n    let f = fs.read_text(\"hello\")";
    compile(fs, wasi).unwrap();
    assert_eq!(compile(fs, browser).unwrap_err().code, "E0622");
    let unsupported = fs.replace("read_text", "canonicalize");
    assert_eq!(compile(&unsupported, wasi).unwrap_err().code, "E0622");
}

#[test]
fn saturating_vector_arithmetic() {
    let src = r#"
import core.simd
fn main():
    let a: [i8; 4] = [127, -128, 20, 50]
    let b: [i8; 4] = [1, -1, -20, 90]
    let result = simd.saturating_add(a, b)
    assert(result[0] == 127 and result[1] == -128 and result[2] == 0 and result[3] == 127)
    let c: [u16; 2] = [7, 65535]
    let d: [u16; 2] = [8, 1]
    let diff = simd.saturating_sub(c, d)
    assert(diff[0] == 0 and diff[1] == 65534)
"#;
    let arm = target("aarch64-unknown-linux-gnu");
    interpret(&compile(src, arm).unwrap(), 10000).unwrap();
    let floats =
        "import core.simd\nfn main():\n    let v = simd.saturating_add([1.0, 2.0], [2.0, 1.0])";
    assert_eq!(compile(floats, arm).unwrap_err().code, "E0621");
}

#[test]
fn clang_accepts_generated_target_layout_contracts_without_sdk_headers() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    // Clang's freestanding stddef.h/stdint.h do not require a target libc.
    // This checks the C side of the header contract independently from LLVM
    // lowering. A linked driver is still required to check actual calls.
    let src = r#"
@repr(C)
@packed
struct Packed:
    tag: u8
    number: u64

@repr(C)
@align(8)
struct Aligned:
    value: u8

@repr(C)
struct Probe:
    byte: u8
    count: usize
    number: f64
    data: *const u8
    callback: fn(u8) -> i32
    packed: Packed
    slots: [Aligned; 3]

@export("probe_size")
pub extern "C" fn probe_size(p: *const Probe) -> usize:
    return size_of(Probe)
"#;
    for &t in TARGETS {
        let header = compile(src, t).unwrap().world.header();
        assert!(header.contains("offsetof(struct Probe, callback)"));
        let mut cmd = Command::new(std::env::var_os("TEP_CLANG").unwrap_or_else(|| "clang".into()))
            .args([
                "-target",
                t.llvm_triple,
                "-x",
                "c",
                "-ffreestanding",
                "-std=c17",
                "-fsyntax-only",
                "-",
            ])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        cmd.stdin
            .take()
            .unwrap()
            .write_all(header.as_bytes())
            .unwrap();
        let out = cmd.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}\n{}\n{header}",
            t.triple,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
