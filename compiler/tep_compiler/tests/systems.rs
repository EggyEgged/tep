use tep_compiler::{Config, check};
use tep_frontend::{Source, parser::frontend};

fn reject(line: &str, code: &str) {
    let src = format!(
        "import core.ptr\nimport core.arch\nimport core.simd\nfn probe(p: *mut u32, q: *const u32):\n    {line}\n"
    );
    let (module, errors) = frontend(&Source::new(0, "probe.tep", &src));
    assert!(errors.is_empty(), "{line} {errors:?}");
    let errors = check(
        module,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap_err();
    assert_eq!(errors[0].code, code, "{line} {errors:?}");
}
#[test]
fn unchecked_operations_need_explicit_permission() {
    for line in [
        "arch.asm(\"nop\", \"\")",
        "ptr.write_unaligned(p, 0)",
        "let x = ptr.read_unaligned(p)",
        "ptr.write_volatile(p, 0)",
        "let x = ptr.read_volatile(q)",
        "ptr.deallocate(ptr.allocate(4, 4))",
        "ptr.fill(p, 0, 1)",
        "ptr.move_bytes(p, p, 1)",
        "ptr.set_allocator(p, p)",
    ] {
        reject(line, "E0601");
    }
}

#[test]
fn unsafe_does_not_bypass_operand_validation() {
    for line in [
        "ptr.write_unaligned(q, 7)",
        "let m: *mut u8 = ptr.cast(q)",
        "arch.asm(\"nop\", \"~{invalid}\")",
        "arch.asm(\"$0\", \"\")",
        "arch.asm(\"nop\", \"r\", &q)",
        "let a: String = arch.asm(\"nop\", \"=r\")",
        "ptr.fill(q, 0, 2)",
    ] {
        reject(&format!("unsafe:\n        {line}"), "E0620");
    }
}

#[test]
fn shuffle_bounds_and_unsupported_lanes() {
    for line in [
        "let v = simd.shuffle([1, 2], [1, 2])",
        "let v = simd.add([1, 2, 3], [1, 2, 3])",
        "let v = simd.sum([true, false])",
        "let v = simd.div([1, 2], [1, 2])",
    ] {
        reject(line, "E0621");
    }
}
