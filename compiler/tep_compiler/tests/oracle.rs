use tep_compiler::{
    Config, Program, check,
    interpreter::interpret,
    mir::{Op, Place, Rvalue},
};
use tep_frontend::{Source, parser::frontend};

fn compile(source: &str) -> Program {
    let (module, errors) = frontend(&Source::new(0, "oracle.tep", source));
    assert!(errors.is_empty(), "{errors:?}");
    check(module, Config::default()).unwrap()
}

#[test]
fn allocation_and_destruction_counts() {
    let p = compile(include_str!("../../../tests/runtime/watch.tep"));
    let trace = interpret(&p, 100_000).unwrap();
    assert_eq!(trace.destructors, ["Watch.__drop"]);
    assert_eq!((trace.allocations, trace.frees), (2, 2));
    let p = compile(include_str!("../../../tests/runtime/drop.tep"));
    let trace = interpret(&p, 100_000).unwrap();
    assert_eq!(trace.destructors, vec!["Log.__drop"; 13]);
    assert_eq!(trace.allocations, 0);
    let p = compile(include_str!("../../../examples/decoder.tep"));
    assert_eq!(interpret(&p, 100_000).unwrap().allocations, 0);
}

#[test]
fn corrupted_drop_plan_is_detected() {
    // Deliberately corrupt MIR after checking. The oracle must independently
    // detect a missing deallocation and an unconditional second destruction.
    let mut p = compile("fn main():\n    let s = String.from(\"live\")");
    let block = &mut p.functions.get_mut("main").unwrap().blocks[0];
    let pos = block
        .stmts
        .iter()
        .rposition(|inst| matches!(inst.kind, Op::Destroy(..)))
        .unwrap();
    let mut destroy = block.stmts.remove(pos);
    assert!(
        interpret(&p, 10000)
            .unwrap_err()
            .message
            .contains("unreleased")
    );
    let block = &mut p.functions.get_mut("main").unwrap().blocks[0];
    block.stmts.insert(pos, destroy.clone());
    if let Op::Destroy(_, flag) = &mut destroy.kind {
        *flag = None
    }
    block.stmts.insert(pos + 1, destroy);
    assert!(interpret(&p, 10000).unwrap_err().message.contains("moved"));
}

#[test]
fn corrupted_read_and_loop_budget() {
    let mut p = compile("fn main():\n    let a = 17\n    print(a)");
    let block = &mut p.functions.get_mut("main").unwrap().blocks[0];
    let Op::Set(dst, value) = &mut block.stmts[0].kind else {
        panic!()
    };
    *value = Rvalue::Read(Place::new(dst.base));
    assert!(
        interpret(&p, 10000)
            .unwrap_err()
            .message
            .contains("uninitialized")
    );
    let p = compile("fn main():\n    while true:\n        pass");
    assert!(
        interpret(&p, 100)
            .unwrap_err()
            .message
            .contains("step limit")
    );
}

#[test]
fn partial_reinitialization_and_text() {
    let p = compile(
        "struct Pair:\n    left: String\n    right: String\nfn main():\n    var p = Pair(left=String.from(\"a\"), right=String.from(\"b\"))\n    let saved = p\n    p.left = String.from(\"first\")\n    p.right = String.from(\"second\")\n    print(p.right)\n    for line in \" 45 \\r\\n8\".lines():\n        print(line.trim().parse_u32().expect(\"decimal\"))",
    );
    let trace = interpret(&p, 100_000).unwrap();
    assert_eq!(trace.stdout, "second\n45\n8\n");
    assert_eq!((trace.allocations, trace.frees), (4, 4));
}

#[test]
fn overlapping_exclusive_loans_in_rewritten_mir() {
    let mut p = compile(
        "fn main():\n    var a = 1\n    var b = 2\n    let x = &mut a\n    let y = &mut b\n    *x = 4\n    *y = 5",
    );
    let body = p.functions.get_mut("main").unwrap();
    let a = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("a"))
        .unwrap();
    for stmt in &mut body.blocks[0].stmts {
        if let Op::Set(_, Rvalue::Borrow(true, place)) = &mut stmt.kind {
            place.base = a
        }
    }
    let error = interpret(&p, 10000).unwrap_err();
    assert!(error.message.contains("active loan"), "{error:?}");
    assert!(!error.labels.is_empty());
}

#[test]
fn corrupted_slice_survives_growth() {
    let mut p = compile(
        "fn main():\n    var a = [1]\n    let s = &a[0..1]\n    print(s[0])\n    a.push(2)",
    );
    let body = p.functions.get_mut("main").unwrap();
    let s = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("s"))
        .unwrap();
    let block = &mut body.blocks[0];
    let read = block
        .stmts
        .iter()
        .find(|stmt| matches!(&stmt.kind,Op::Bounds(place,_) if place.base==s))
        .unwrap()
        .clone();
    let push = block
        .stmts
        .iter()
        .position(|stmt| {
            matches!(
                &stmt.kind,
                Op::Set(_, Rvalue::Builtin(tep_compiler::mir::Builtin::Push, _))
            )
        })
        .unwrap();
    block.stmts.insert(push + 1, read);
    let error = interpret(&p, 10000).unwrap_err();
    assert!(
        error.message.contains("active loan") || error.message.contains("stale view"),
        "{error:?}"
    );
}

#[test]
fn failed_growth_returns_item_once() {
    let p = compile(include_str!("../../../tests/runtime/failure.tep"));
    let out = tep_compiler::interpreter::interpret_with_buffer_limit(&p, 10000, 0).unwrap();
    assert_eq!(out.stdout, "retained\n37\n");
    assert_eq!(out.destructors, ["Token.__drop"]);
    assert_eq!(out.allocations, out.frees);
}

#[test]
fn corrupted_indirect_signature_is_rejected() {
    let mut p = compile(
        "fn twice(x:i32) -> i32:\n    return x+x\nfn main():\n    let f=twice\n    print(f(2))",
    );
    for inst in &mut p.functions.get_mut("main").unwrap().blocks[0].stmts {
        if let Op::Set(_, Rvalue::Indirect(_, args)) = &mut inst.kind {
            args.clear()
        }
    }
    let error = interpret(&p, 10000).unwrap_err();
    assert!(error.message.contains("invalid indirect call signature"));
}

#[test]
fn rewritten_write_conflicts_with_a_loan_in_owned_heap_storage() {
    for (owner, read) in [
        ("Box.new(&a)", "**outer"),
        ("[&a]", "*outer[0]"),
        ("Box.new([&a])", "*outer[0]"),
    ] {
        let src = format!(
            "fn main():\n    var a = 1\n    var b = 2\n    let outer = {owner}\n    b = 9\n    print({read})"
        );
        let mut p = compile(&src);
        assert_eq!(interpret(&p, 10000).unwrap().stdout, "1\n");
        let body = p.functions.get_mut("main").unwrap();
        let find = |name| {
            body.locals
                .iter()
                .position(|l| l.name.as_deref() == Some(name))
                .unwrap()
        };
        let (a, b) = (find("a"), find("b"));
        let write = body.blocks[0]
            .stmts
            .iter_mut()
            .rfind(|s| matches!(&s.kind,Op::Set(dst,_) if dst.base==b))
            .unwrap();
        let Op::Set(dst, _) = &mut write.kind else {
            unreachable!()
        };
        dst.base = a;
        let error = interpret(&p, 10000).unwrap_err();
        assert!(error.message.contains("active loan"), "{src}: {error:?}");
    }
}

#[test]
fn live_nested_loan_blocks_rewritten_store() {
    let mut p = compile(
        "fn main():\n    var x=10\n    var y=20\n    let inner=&x\n    let outer=&inner\n    y=30\n    print(**outer)",
    );
    let body = p.functions.get_mut("main").unwrap();
    let named = |name| {
        body.locals
            .iter()
            .position(|l| l.name.as_deref() == Some(name))
            .unwrap()
    };
    let (x, y) = (named("x"), named("y"));
    let last = body.blocks[0]
        .stmts
        .iter_mut()
        .rev()
        .find(|s| matches!(&s.kind,Op::Set(p,_) if p.base==y))
        .unwrap();
    if let Op::Set(p, _) = &mut last.kind {
        p.base = x;
    }
    assert!(
        interpret(&p, 10000)
            .unwrap_err()
            .message
            .contains("active loan")
    );
}
