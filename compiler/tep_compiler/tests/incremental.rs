use tep_compiler::{CheckSession, Config, Program, check_with_workers, interpreter::interpret};
use tep_frontend::{Diagnostic, Source, ast::Module, parser::frontend};

fn parse(text: &str) -> Module {
    let (module, errors) = frontend(&Source::new(0, "test.tep", text));
    assert!(errors.is_empty(), "{errors:?}");
    module
}

fn compare(a: Result<Program, Vec<Diagnostic>>, b: Result<Program, Vec<Diagnostic>>) {
    match (a, b) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a.warnings, b.warnings);
            assert_eq!(a.world.items, b.world.items);
            assert_eq!(format!("{:?}", a.functions), format!("{:?}", b.functions));
        }
        (Err(a), Err(b)) => assert_eq!(a, b),
        _ => panic!("checker disagreement"),
    }
}

#[test]
fn session_rechecks_edits_and_discards_rejections() {
    let mut session = CheckSession::default();
    let text = "fn f() -> i32:\n    return 1\nfn main():\n    print(f())\n";
    for digit in [1, 2, 3, 9, 0, 9] {
        let src = text.replace("return 1", &format!("return {digit}"));
        let p = session.check(parse(&src), Config::default()).unwrap();
        assert_eq!(interpret(&p, 1000).unwrap().stdout, format!("{digit}\n"));
        let broken = src.replace(&format!("return {digit}"), "return z");
        for _ in 0..2 {
            let e = session
                .check(parse(&broken), Config::default())
                .unwrap_err();
            assert_eq!(e[0].code, "E0201");
        }
    }
}

#[test]
fn dependency_and_span_changes_match_clean_checks() {
    let mut session = CheckSession::default();
    let generic = "fn id[T](x: T) -> T:\n    return x\nfn main():\n    print(id(3))\n";
    let constant = "const VALUE: i32 = 1\nfn main():\n    print(VALUE)\n";
    let item = "struct Data:\n    x: i32\nfn main():\n    print(Data(x=3).x)\n";
    let trait_impl = "trait Num:\n    fn num(self) -> i32\nimpl Num for i32:\n    fn num(self) -> i32:\n        return self\nfn main():\n    print(1)\n";
    for text in [
        generic.to_string(),
        generic.replace("return x", "return z"),
        generic.to_string(),
        generic.replace("id(3)", "id(7512345)"),
        generic.replace("id(3)", "id(unknown)"),
        generic.to_string(),
        constant.to_string(),
        constant.replace("= 1", "= 8"),
        item.to_string(),
        item.replacen("x:", "y:", 1),
        format!("# λ🙂\n{item}"),
        trait_impl.to_string(),
        trait_impl.replace("return self", "return true"),
        "pub fn bad() -> i32:\n    return false\nfn main():\n    pass\n".to_string(),
        "fn main():\n    let x = String.from(\"abc\")\n    let y = x\n    print(x)\n".to_string(),
    ] {
        let module = parse(&text);
        compare(
            session.check(module.clone(), Config::default()),
            check_with_workers(module, Config::default(), 1),
        );
    }
}

#[test]
fn configuration_and_embedded_helpers_match_full_collection() {
    let text = "fn main():\n    let s = \"café\"\n    print(s.contains(\"é\"))\n";
    let mut normal = Config::default();
    let mut session = CheckSession::default();
    let full = Config {
        cfg: ["unused".into()].into(),
        ..normal.clone()
    };
    let a = session.check(parse(text), normal.clone());
    assert!(a.is_ok(), "{:?}", a.as_ref().err());
    compare(a, session.check(parse(text), full));
    normal.executable = false;
    let lib = parse("pub fn f() -> i32:\n    return 9\n");
    assert!(session.check(lib.clone(), normal).is_ok());
    assert!(session.check(lib, Config::default()).is_err());
}

#[test]
fn parallel_results_and_error_order_match_serial() {
    for bad in [true, false] {
        let mut source = String::new();
        for i in 0..128 {
            let rhs = if bad && i % 7 == 0 { "true" } else { "3" };
            source.push_str(&format!("fn unit{i}() -> i32:\n    return {rhs}\n"));
        }
        source.push_str("fn main():\n    print(unit0())\n");
        let module = parse(&source);
        for n in [2, 4, 8] {
            compare(
                check_with_workers(module.clone(), Config::default(), 1),
                check_with_workers(module.clone(), Config::default(), n),
            );
        }
    }
}

#[test]
fn embedded_metadata_preserves_deferred_field_resolution_order() {
    let check = |text: &str| check_with_workers(parse(text), Config::default(), 1);
    let conflicting = "const WIDTH: usize = size_of(Ordering)
struct Aardvark:
    foo: [u8; WIDTH]
    foo: i32
struct Bat:
    data: Unknown
fn main():
    print(42)
";
    let errors = check(conflicting).unwrap_err();
    assert_eq!(errors[0].code, "E0201");
    assert_eq!(errors[0].span.start, conflicting.find("Unknown").unwrap());

    for n in [47, 48, 49] {
        let mut text = String::new();
        for i in 0..n {
            let next = if i + 1 == n {
                "Ordering".to_string()
            } else {
                format!("Aard{:02}", i + 1)
            };
            text.push_str(&format!(
                "const WIDTH{i}: usize = size_of({next})\nstruct Aard{i:02}:\n    foo: [u8; WIDTH{i}]\n"
            ));
        }
        text.push_str("fn main():\n    print(42)\n");
        let result = check(&text);
        if n == 47 {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err()[0].code, "E0309");
        }
    }
    for ty in ["Option[&'static i32]", "SliceIter['static, i32]"] {
        let text =
            format!("struct Aardvark:\n    callback: fn() -> {ty}\nfn main():\n    print(42)\n");
        check(&text).unwrap();
    }
}
