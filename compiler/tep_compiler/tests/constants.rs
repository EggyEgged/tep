use tep_compiler::{Config, Program, check, interpreter::interpret};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(source: &str, config: Config) -> Result<Program, Diagnostic> {
    let (module, errors) = frontend(&Source::new(0, "constants.tep", source));
    assert!(errors.is_empty(), "{errors:?}");
    check(module, config).map_err(|mut ds| ds.remove(0))
}

fn reject(source: &str, needle: &str) {
    let error = compile(
        source,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap_err();
    assert!(error.message.contains(needle), "{error:?}: {source}");
}

#[test]
fn generated_table_matches_runtime() {
    let program = compile(
        include_str!("../../../examples/systems/lookup.tep"),
        Config::default(),
    )
    .unwrap();
    let expected: String = (0..16u8).map(|i| format!("{}\n", i.count_ones())).collect();
    assert_eq!(interpret(&program, 20000).unwrap().stdout, expected);
}

#[test]
fn records_layout_and_alias_lengths() {
    let source = r#"
type Row[T, const N: usize] = [T; N]
type Image[const N: usize] = Row[Row[u8, N], N]
const SIDE: usize = 2
type Square = Image[SIDE]
struct A:
    data: [u8; WIDTH]
const WIDTH: usize = size_of(Z)
@repr(C)
struct Z:
    kind: u8
    payload: u32
const_assert(8 == size_of(A))
const_assert(true or 1 / 0 == 0)
const_assert(align_of(Z) == 4 and offset_of(Z, payload) == 4)
const_assert(size_of(Square) == 4)
const fn header(v: u32) -> Z:
    var z = Z(payload=v, kind=0)
    z.kind += 1
    return z
const HEADER: Z = header(77)
const_assert(HEADER.payload == 77)
fn main():
    print(HEADER.kind)
    print(HEADER.payload)
"#;
    let program = compile(source, Config::default()).unwrap();
    assert_eq!(interpret(&program, 1000).unwrap().stdout, "1\n77\n");
}

#[test]
fn conditional_declarations_and_lexical_scope() {
    let source = r#"
@cfg("big")
const VALUE: i32 = 5
@cfg_not("big")
const VALUE: i32 = 3
@cfg("target_os=none")
fn unused():
    missing()
const_assert(cfg("target_arch=x86_64"))
const outer: i32 = 2
const NEXT: i32 = outer + 1
const fn compute(outer: i32) -> i32:
    var result = 0
    for i in 0..outer:
        if i == 0:
            continue
        if i == 4:
            break
        result += NEXT
    return result
const RESULT: i32 = compute(VALUE)
fn main():
    print(RESULT)
"#;
    for (flag, expected) in [(false, "6\n"), (true, "9\n")] {
        let mut config = Config::default();
        if flag {
            config.cfg.insert("big".into());
        }
        let program = compile(source, config).unwrap();
        assert_eq!(interpret(&program, 1000).unwrap().stdout, expected);
    }
}

#[test]
fn errors_are_bounded_and_source_located() {
    reject("const_assert(true or 0)", "bool");
    reject("const fn side():\n    print(1)", "not allowed");
    reject(
        "const fn side():\n    if false:\n        print(1)",
        "not allowed",
    );
    reject(
        "const fn side():\n    unsafe:\n        print(1)",
        "not allowed",
    );
    reject("const_assert(1 > 2)", "compile-time assertion failed");
    reject(
        "const fn f() -> i32:\n    return f()\nconst N: i32 = f()",
        "recursive",
    );
    reject(
        "const fn f() -> i32:\n    while true:\n        pass\nconst N: i32 = f()",
        "limit exceeded",
    );
    reject(
        "const A: [u32; 2] = [1, 2]\nconst N: u32 = A[2]",
        "out of bounds",
    );
    reject(
        "const fn f(x: u8) -> u8:\n    return x + 1\nconst N: u8 = f(255)",
        "overflow",
    );
    reject(
        "fn side() -> i32:\n    print(1)\n    return 2\nconst N: i32 = side()",
        "const functions",
    );
    reject(
        "struct SizeCycle:\n    field: [u8; SIZE]\nconst SIZE: usize = size_of(SizeCycle)",
        "cyclic",
    );
    reject(
        "type Data[const N: usize] = [i32; N]\nconst LENGTH: i32 = 3\ntype Bad = Data[LENGTH]",
        "usize",
    );
    reject(
        "type Data[const N: usize] = [i32; N]\ntype Bad = Data[16777217]",
        "array length",
    );
    reject(
        "struct Pair:\n    x: i32\n    y: i32\nconst BAD: Pair = Pair(x=1, x=2)",
        "duplicate",
    );
}

#[test]
fn nested_calls_fail_before_exhausting_the_compiler_stack() {
    let functions: String = (0..60)
        .map(|i| format!("const fn step{i}() -> i32:\n    return step{}()\n", i + 1))
        .collect();
    reject(&format!("{functions}const N: i32 = step0()"), "nested");
}
