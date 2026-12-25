use std::{path::Path, process::Command};

fn tep(path: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(args)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{path:?} {args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn fixture(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

#[test]
fn vector_and_scalar_profiles_agree() {
    let source = fixture("examples/systems/simd.tep");
    for args in [
        &["interpret"][..],
        &["run"],
        &["run", "--release"],
        &["run", "--cfg", "simd_scalar"],
    ] {
        assert_eq!(tep(&source, args), "9\n2\n");
    }
    let ir = tep(&source, &["build", "--emit", "ir"]);
    for instruction in [
        "fmul <4 x float>",
        "fadd <4 x float>",
        "shufflevector",
        "icmp slt <4 x i32>",
    ] {
        assert!(ir.contains(instruction), "{instruction}");
    }
    let scalar = tep(&source, &["build", "--cfg", "simd_scalar", "--emit", "ir"]);
    assert!(!scalar.contains("fmul <4 x float>"));
}

#[test]
fn integer_vectors_wrap_and_endian_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.tep");
    std::fs::write(
        &path,
        r#"import core.simd
import core.bytes
fn main():
    let x: [u8; 4] = [255, 128, 1, 4]
    let a = simd.add(x, x)
    assert(a[0] == 254 and a[1] == 0)
    assert(simd.sum(a) == 8)
    let b = simd.sub(a, x)
    let eq = simd.eq(b, x)
    assert(eq[0] and eq[1] and eq[2] and eq[3])
    let d: simd.F64x2 = [1.0, 2.0]
    assert(simd.sum(simd.div(d, d)) == 2.0)
    let n: u64 = 0x1234567890abcdef
    assert(bytes.swap(n) == 0xefcdab9078563412)
    assert(bytes.from_le(bytes.to_le(n)) == n)
    print(bytes.from_be(bytes.to_be(n)))
"#,
    )
    .unwrap();
    for args in [
        &["interpret"][..],
        &["run", "--release"],
        &["run", "--cfg", "simd_scalar"],
    ] {
        assert_eq!(tep(&path, args), format!("{}\n", 0x1234567890abcdefu64));
    }
}

#[test]
fn hosted_storage_and_allocator_recovery() {
    assert_eq!(
        tep(&fixture("tests/runtime/storage.tep"), &["interpret"]),
        ""
    );
    for args in [&["run"][..], &["run", "--release"]] {
        assert_eq!(
            tep(&fixture("examples/systems/allocator.tep"), args),
            "42\n33\n0\n8\n"
        );
        assert_eq!(tep(&fixture("tests/runtime/storage.tep"), args), "");
    }
}

#[test]
fn cpu_module_and_barriers_verify_without_native_execution() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("asm.tep");
    std::fs::write(
        &path,
        r#"import core.arch
import core.ptr
fn main():
    var n: u32 = 42
    let p = ptr.from_mut(&mut n)
    unsafe:
        let v = ptr.read_volatile(p)
        let y: u32 = arch.asm("bswap $0", "=r,0,~{cc}", v)
        arch.compiler_barrier()
        arch.fence()
        ptr.write_volatile(p, y)
"#,
    )
    .unwrap();
    let ir = tep(&path, &["build", "--emit", "ir"]);
    for fragment in [
        "load volatile i32",
        "store volatile i32",
        "asm sideeffect",
        "~{memory}",
        "fence seq_cst",
    ] {
        assert!(ir.contains(fragment), "{fragment}");
    }
    for source in [path, fixture("examples/systems/cpu.tep")] {
        let file = dir.path().join("test.ll");
        std::fs::write(&file, tep(&source, &["build", "--emit", "ir"])).unwrap();
        assert!(
            Command::new("opt")
                .args(["-passes=verify", "-disable-output"])
                .arg(&file)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("clang")
                .arg("-c")
                .arg(&file)
                .arg("-o")
                .arg(dir.path().join("test.o"))
                .status()
                .unwrap()
                .success()
        );
    }
}
