use std::process::Command;
use tep_compiler::{Config, check, interpreter::interpret};
use tep_frontend::{Sources, parser::frontend};
use tep_llvm::{Artifact, compile, llvm_ir};

fn check_program(source: &str, fast: bool, failure: Option<&str>) {
    let mut sources = Sources::default();
    sources.add("ranges.tep", source);
    let (module, errors) = frontend(&sources[0]);
    assert!(errors.is_empty(), "{errors:?}");
    let program = check(module, Config::default()).unwrap();
    let ir = llvm_ir(&program, &sources).unwrap();
    assert_eq!(ir.contains("label %fast"), fast, "{source}");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ranges");
    compile(&ir, &path, Artifact::Executable, "release").unwrap();
    let result = Command::new(path).output().unwrap();
    if let Some(message) = failure {
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains(message), "{stderr}");
    } else {
        assert!(result.status.success(), "{result:?}");
        let expected = interpret(&program, 1000000).unwrap();
        assert_eq!(result.stdout, expected.stdout.as_bytes());
    }
}

const SUM: &str = "fn sum(a: &[i32], n: usize, start: i64) -> i64:
    var total = start
    for i in 0..n:
        total += i64.from(a[i])
    return total
";

#[test]
fn widened_reduction_and_first_failure() {
    check_program(
        &format!(
            "{SUM}
fn main():
    let a = [i32.MAX, i32.MIN, 2, 3, 4]
    print(sum(&a, 0, i64.MIN))
    print(sum(&a, 5, 0))
    print(sum(&a, 1, i64.MIN))
    print(sum(&[0], 1, i64.MAX))
"
        ),
        true,
        None,
    );
    for (value, start, n, error) in [
        (1, "i64.MAX", 2, "integer overflow"),
        (-1, "i64.MIN", 2, "integer overflow"),
        (1, "i64.MIN", 2, "index out of bounds"),
        (0, "0", 5, "index out of bounds"),
    ] {
        check_program(
            &format!(
                "{SUM}
fn main():
    print(sum(&[{value}], {n}, {start}))
"
            ),
            true,
            Some(error),
        );
    }
}

#[test]
fn reduction_requires_a_unique_accumulator_update() {
    check_program(
        "fn main():
    let a = [1, 2, 3]
    var total: i64 = 0
    for i in 0..a.len():
        total += i64.from(a[i])
        total = i64.MAX
    print(total)
",
        true,
        Some("integer overflow"),
    );
}

#[test]
fn stride_requires_exact_induction_and_handles_nonzero_start() {
    check_program(
        "fn scale(x: usize) -> usize:
    return (x & 3) * 19 + x * 13

fn main():
    var out: Vec[usize] = Vec.with_capacity(40)
    out.push(18)
    for i in 7..38:
        out.push(scale(i))
    for n in &out:
        print(*n)
",
        true,
        None,
    );
    check_program(
        "fn main():
    var a: Vec[usize] = Vec.with_capacity(3)
    for i in usize.MAX - 3..usize.MAX:
        a.push(i * 3)
",
        true,
        Some("integer overflow"),
    );
}

#[test]
fn effectful_calls_and_nonunit_steps_keep_the_original_loop() {
    check_program(
        "fn effect(i: usize) -> usize:
    print(i)
    return i * 7

fn main():
    var a: Vec[usize] = Vec.with_capacity(5)
    for i in 0..5:
        a.push(effect(i))
    for i in (0..a.len()).step_by(2):
        print(a[i])
",
        false,
        None,
    );
}

#[test]
fn two_pushes_cannot_share_one_capacity_proof() {
    check_program(
        "fn main():
    var v: Vec[usize] = Vec.with_capacity(7)
    for i in 0..7:
        v.push(i)
        v.push(i * 3)
    print(v.len())
    print(v.capacity())
    print(v[13])
",
        false,
        None,
    );
}

#[test]
fn reserved_copy_requires_an_exact_slice_and_preserves_growth() {
    let source = "fn append(out: &mut Vec[i32], values: &[i32]):
    out.reserve(values.len())
    for v in values:
        out.push(*v)

fn main():
    var out: Vec[i32] = Vec.with_capacity(1)
    out.push(42)
    let a = [i32.MIN, 0, 1, i32.MAX, 23]
    append(&mut out, &a)
    append(&mut out, &a)
    print(out.len())
    for v in &out:
        print(*v)
";
    for (text, optimized) in [
        (source.to_owned(), true),
        (source.replace("out.push(*v)", "out.push(3)"), false),
        (
            source.replace("out.push(*v)", "print(*v)\n        out.push(*v)"),
            false,
        ),
        (
            source.replace("out.reserve(values.len())", "out.reserve(1)"),
            false,
        ),
    ] {
        check_program(&text, false, None);
        let mut sources = Sources::default();
        sources.add("bulk.tep", &text);
        let (module, errors) = frontend(&sources[0]);
        assert!(errors.is_empty(), "{errors:?}");
        let program = check(module, Config::default()).unwrap();
        let ir = llvm_ir(&program, &sources).unwrap();
        assert_eq!(ir.contains("call i32 @tep_rt_append(ptr %a0"), optimized);
    }
}
