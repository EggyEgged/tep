use tep_compiler::{Config, Program, check};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(text: &str) -> Result<Program, Vec<Diagnostic>> {
    let (m, errors) = frontend(&Source::new(0, "test", text));
    assert!(errors.is_empty(), "{errors:?}");
    check(m, Config::default())
}
#[test]
fn milestone_programs() {
    for text in [
        include_str!("../../../examples/hello.tep"),
        include_str!("../../../examples/add.tep"),
        include_str!("../../../examples/evens.tep"),
    ] {
        compile(text).unwrap();
    }
}
#[test]
fn errors() {
    for (code, body) in [
        ("E0301", "let n: u8 = 256"),
        ("E0301", "let n: i8 = -129"),
        ("E0302", "let items = []"),
        (
            "E0301",
            "let a: i32 = 1\n    let b: u32 = 1\n    print(a + b)",
        ),
        ("E0301", "if 1:\n        pass"),
        ("E0301", "print(true + 1)"),
        ("E0301", "print(1.0 % 2.0)"),
        ("E0201", "missing()"),
        ("E0402", "let a = 1\n    a += 1"),
        ("E0311", "break"),
    ] {
        let e = compile(&format!("fn main():\n    {body}\n")).unwrap_err();
        assert_eq!(e[0].code, code, "{body} {e:?}");
    }
}
#[test]
fn inference_and_returns() {
    compile("fn main():\n    let a = -128\n    take(a)\nfn take(n: i8):\n    print(n)").unwrap();
    let e = compile("fn main() -> i32:\n    if false:\n        return 42").unwrap_err();
    assert_eq!(e[0].code, "E0310");
    compile("fn main() -> i32:\n    while true:\n        pass").unwrap();
}
