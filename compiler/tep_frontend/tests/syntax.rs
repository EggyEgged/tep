use tep_frontend::{ast::*, parser::frontend, *};

fn tokens(s: &str) -> Vec<Token> {
    let (t, e) = lex(&Source::new(0, "test", s));
    assert!(e.is_empty(), "{e:?}");
    t
}

#[test]
fn l01_crlf_bom_comments() {
    let input = "\u{feff}fn main():\r\n  # line\r\n  print(42)";
    let t = tokens(input);
    assert_eq!(t[0].span.start, 3);
    assert_eq!(
        t.iter().find(|x| x.raw == "42").unwrap().span.start,
        input.find("42").unwrap()
    );
    assert_eq!(t.iter().filter(|x| x.kind == Kind::Indent).count(), 1);
    assert_eq!(
        t.iter().rev().take(3).map(|x| x.kind).collect::<Vec<_>>(),
        [Kind::Eof, Kind::Dedent, Kind::Nl]
    );
}
#[test]
fn l02_dedent() {
    let s = Source::new(0, "test", "fn f():\n    pass\n  pass\n");
    let (_, e) = lex(&s);
    assert_eq!(e[0].code, "E0101");
    assert_eq!(s.location(e[0].span.start), (3, 3));
}
#[test]
fn l03_numbers() {
    assert_eq!(
        tokens("1..3 1.0 1e-3 0xA_F 0b1_0 0o077")
            .iter()
            .map(|t| t.kind)
            .collect::<Vec<_>>(),
        [
            Kind::Integer,
            Kind::Symbol,
            Kind::Integer,
            Kind::Float,
            Kind::Float,
            Kind::Integer,
            Kind::Integer,
            Kind::Integer,
            Kind::Nl,
            Kind::Eof
        ]
    );
}
#[test]
fn l04_groups() {
    let t = tokens("fn run():\n  a(\n    b(\n# skip\n 3),\n )\n");
    assert_eq!(t.iter().filter(|x| x.kind == Kind::Nl).count(), 2);
}
#[test]
fn literals_and_comments() {
    let t = tokens(
        r#"## docs
'λ' '\u{1F600}' 'a 'static "a\0" f"{{{name.field}}}" "#,
    );
    assert_eq!(t[0].kind, Kind::Doc);
    assert_eq!(t[2].value(), "😀");
    assert_eq!(t[3].kind, Kind::Life);
    assert_eq!(t[5].value(), "a\0");
}
#[test]
fn malformed_tokens() {
    for s in [
        "0x",
        "1_",
        "123n",
        "2.0_e",
        "0b12",
        "1__2",
        "1e+",
        "'ab'",
        "'\\u{d800}'",
        "\"unfinished",
        "f\"{a\"",
        "f\"{}\"",
        "f\"}\"",
        "[a)",
        "(",
        "]",
        "\tpass",
        "__reserved",
        "a\rb",
        "é",
        "a\0",
    ] {
        assert!(
            !lex(&Source::new(0, "test", s)).1.is_empty(),
            "accepted {s:?}"
        );
    }
}
#[test]
fn precedence() {
    let (m, e) = frontend(&Source::new(
        0,
        "test",
        "fn f():\n  return 1 + 2 * 3 == 7 and true or false",
    ));
    assert!(e.is_empty(), "{e:?}");
    let ItemKind::Function(f) = &m.items[0].kind else {
        panic!()
    };
    let StmtKind::Return(Some(expr)) = &f.body.as_ref().unwrap()[0].kind else {
        panic!()
    };
    let ExprKind::Binary(op, l, _) = &expr.kind else {
        panic!()
    };
    assert_eq!(op, "or");
    assert!(matches!(&l.kind,ExprKind::Binary(op,_,_) if op=="and"));
}
#[test]
fn recovery() {
    let (m, errors) = frontend(&Source::new(
        0,
        "test",
        "fn a()\n    let x =\n    pass\nfn b():\n    return\n",
    ));
    assert_eq!(errors[0].code, "E0102");
    assert_eq!(errors.len(), 2);
    assert_eq!(m.items.len(), 2);
    for s in [
        "a < b < c",
        "1..2..3",
        "let a = _",
        "if x = y:",
        "case Some(n):",
        "2 +",
    ] {
        assert!(
            !frontend(&Source::new(0, "test", format!("fn a():\n    {s}\n")))
                .1
                .is_empty()
        );
    }
}
#[test]
fn handbook_syntax() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut docs = vec![root.join("README.md")];
    for folder in ["guide", "reference", "systems", "tools", "project"] {
        for entry in std::fs::read_dir(root.join("docs").join(folder)).unwrap() {
            docs.push(entry.unwrap().path())
        }
    }
    let mut count = 0;
    for path in docs {
        let text = std::fs::read_to_string(&path).unwrap();
        for block in text.split("\u{60}\u{60}\u{60}tep\n").skip(1) {
            let code = block.split("\u{60}\u{60}\u{60}").next().unwrap();
            let first = code.split_whitespace().next().unwrap();
            let code = if matches!(
                first,
                "pub"
                    | "fn"
                    | "test"
                    | "impl"
                    | "struct"
                    | "enum"
                    | "trait"
                    | "import"
                    | "unsafe"
                    | "type"
                    | "const"
                    | "##"
            ) || first.starts_with('@')
            {
                code.to_string()
            } else {
                format!("fn snippet():\n    {}", code.replace('\n', "\n    "))
            };
            let src = Source::new(0, &path, &code);
            let (_, errors) = frontend(&src);
            assert!(errors.is_empty(), "{path:?}\n{code}\n{errors:?}");
            let formatted = tep_frontend::format::format_source(&src)
                .unwrap_or_else(|e| panic!("{path:?} {code} {e:?}"));
            assert_eq!(
                formatted,
                tep_frontend::format::format_source(&Source::new(0, &path, &formatted)).unwrap(),
                "{path:?} {code}"
            );
            count += 1;
        }
    }
    assert!(count > 60, "{count} fixtures");
}
#[test]
fn malformed_generated_sources_terminate() {
    let mut seed = 31u32;
    let chars = "abc0.'\"_[]\n\r\\():# =*~λ😀".chars().collect::<Vec<_>>();
    for n in 0..1500 {
        let mut s = String::new();
        for _ in 0..n % 120 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            s.push(chars[seed as usize % chars.len()]);
        }
        let src = Source::new(0, "test", s);
        let (t, errors) = lex(&src);
        assert!(
            t.iter()
                .all(|x| src.text.get(x.span.start..x.span.end).is_some())
        );
        if errors.is_empty() {
            parse(&src, &t);
        }
    }
}

#[test]
fn method_docs_follow_the_declaration_indent() {
    let code = "impl Key:
    fn first():
        if true:
            pass

    ## Access the current thread's key.
    ## Return an owned value.
    fn second():
        pass
";
    let src = Source::new(0, "methods.tep", code);
    assert_eq!(tep_frontend::format::format_source(&src).unwrap(), code);
}
