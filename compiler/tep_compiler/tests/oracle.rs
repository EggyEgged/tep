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

#[test]
fn corrupted_overlapping_ancestor_loan_protected_by_call() {
    // Rewritten callee mutates a local indirectly while caller's `&mut` loan is protected.
    let src = r#"fn take_mut(r: &mut i32, s: &mut i32):
    *r = 1
    *s = 2
fn main():
    var a = 10
    var b = 20
    take_mut(&mut a, &mut b)"#;
    let mut p = compile(src);
    let body = p.functions.get_mut("main").unwrap();
    let a = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("a"))
        .unwrap();
    for stmt in &mut body.blocks[0].stmts {
        if let Op::Set(_, Rvalue::Borrow(true, place)) = &mut stmt.kind {
            place.base = a;
        }
    }
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(err.message.contains("active loan"), "{err:?}");
    assert!(!err.labels.is_empty());
}

#[test]
fn corrupted_partial_init_read_and_drop() {
    use tep_compiler::mir::Projection;
    let src = r#"struct Pair:
    a: String
    b: String
fn main():
    var p = Pair(a=String.from("one"), b=String.from("two"))
    let q = p
    p.a = String.from("only")"#;
    let mut p = compile(src);
    let body = p.functions.get_mut("main").unwrap();
    let p_id = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("p"))
        .unwrap();
    let span = body.locals[p_id].span;
    // Inject a read of whole `p` when only `p.a` has been reinitialized.
    let extra = body.locals.len();
    body.locals.push(body.locals[p_id].clone());
    body.blocks[0].stmts.push(tep_compiler::mir::Instruction {
        span,
        kind: Op::Set(Place::new(extra), Rvalue::Read(Place::new(p_id))),
    });
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(
        err.message.contains("uninitialized") || err.message.contains("moved"),
        "{err:?}"
    );
    // Also test dropping a partially initialized struct unconditionally.
    let mut p2 = compile(src);
    let body2 = p2.functions.get_mut("main").unwrap();
    let p_id2 = body2
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("p"))
        .unwrap();
    let span2 = body2.locals[p_id2].span;
    body2.blocks[0].stmts.push(tep_compiler::mir::Instruction {
        span: span2,
        kind: Op::Destroy(Place::new(p_id2), None),
    });
    let err2 = interpret(&p2, 10_000).unwrap_err();
    assert!(
        err2.message.contains("moved") || err2.message.contains("uninitialized"),
        "{err2:?}"
    );
    let _ = Projection::Field(0);
}

#[test]
fn corrupted_repeated_cursor_step_returns_error() {
    use tep_compiler::mir::Builtin;
    let mut p = compile("fn main():\n    for s in [String.from(\"only\")]:\n        print(s)");
    let body = p.functions.get_mut("main").unwrap();
    let mut found = None;
    for (bi, block) in body.blocks.iter().enumerate() {
        for (si, inst) in block.stmts.iter().enumerate() {
            if matches!(
                &inst.kind,
                Op::Set(_, Rvalue::Builtin(Builtin::CursorNext, _))
            ) {
                found = Some((bi, si, inst.clone()));
            }
        }
    }
    let (bi, si, step) = found.unwrap();
    body.blocks[bi].stmts.insert(si + 1, step);
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(
        err.message.contains("out of bounds") || err.message.contains("projection"),
        "{err:?}"
    );
}

#[test]
fn corrupted_write_through_shared_box_and_nested_ref() {
    use tep_compiler::mir::Projection;
    // Write through `&Box[T]`.
    let mut p = compile("fn main():\n    var b = Box.new(1)\n    let r = &b\n    print(**r)");
    let body = p.functions.get_mut("main").unwrap();
    let r = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("r"))
        .unwrap();
    let span = body.locals[r].span;
    let pos = body.blocks[0]
        .stmts
        .iter()
        .position(|s| matches!(&s.kind, Op::Set(dst, _) if dst.base == r))
        .unwrap();
    body.blocks[0].stmts.insert(
        pos + 1,
        tep_compiler::mir::Instruction {
            span,
            kind: Op::Set(
                Place::new(r)
                    .project(Projection::Deref)
                    .project(Projection::Deref),
                Rvalue::Constant(tep_compiler::mir::Constant::Int(9)),
            ),
        },
    );
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(err.message.contains("shared loan"), "{err:?}");

    // Write through `&(&mut T)`.
    let mut p2 =
        compile("fn main():\n    var x = 1\n    let m = &mut x\n    let r = &m\n    print(**r)");
    let body2 = p2.functions.get_mut("main").unwrap();
    let r2 = body2
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("r"))
        .unwrap();
    let span2 = body2.locals[r2].span;
    let pos2 = body2.blocks[0]
        .stmts
        .iter()
        .position(|s| matches!(&s.kind, Op::Set(dst, _) if dst.base == r2))
        .unwrap();
    body2.blocks[0].stmts.insert(
        pos2 + 1,
        tep_compiler::mir::Instruction {
            span: span2,
            kind: Op::Set(
                Place::new(r2)
                    .project(Projection::Deref)
                    .project(Projection::Deref),
                Rvalue::Constant(tep_compiler::mir::Constant::Int(9)),
            ),
        },
    );
    let err2 = interpret(&p2, 10_000).unwrap_err();
    assert!(err2.message.contains("shared loan"), "{err2:?}");
}

#[test]
fn corrupted_reserved_place_write_is_rejected() {
    let mut p = compile("fn main():\n    var x = 1\n    x = 2\n    print(x)");
    let body = p.functions.get_mut("main").unwrap();
    let x = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("x"))
        .unwrap();
    let span = body.locals[x].span;
    let block = &mut body.blocks[0];
    let res_pos = block
        .stmts
        .iter()
        .position(|s| matches!(&s.kind, Op::Reserve(pl) if pl.base == x))
        .unwrap();
    block.stmts.insert(
        res_pos + 1,
        tep_compiler::mir::Instruction {
            span,
            kind: Op::Set(
                Place::new(x),
                Rvalue::Constant(tep_compiler::mir::Constant::Int(7)),
            ),
        },
    );
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(
        err.message.contains("reserved") || err.message.contains("active loan"),
        "{err:?}"
    );
    assert!(!err.labels.is_empty());
}

#[test]
fn corrupted_dangling_return_caught_even_when_ignored() {
    let src = r#"fn leak(x: &i32) -> &i32:
    return x
fn main():
    let a = 1
    let _ = leak(&a)"#;
    let mut p = compile(src);
    let body = p.functions.get_mut("leak").unwrap();
    let span = body.locals[0].span;
    let local_id = body.locals.len();
    body.locals.push(tep_compiler::mir::LocalDecl {
        name: Some("local".into()),
        ty: tep_compiler::types::Ty::I32,
        mutable: false,
        cursor: false,
        span,
    });
    let ref_id = body.locals.len();
    body.locals.push(tep_compiler::mir::LocalDecl {
        name: None,
        ty: tep_compiler::types::Ty::I32.reference(false),
        mutable: false,
        cursor: false,
        span,
    });
    body.blocks[0].stmts.clear();
    body.blocks[0].stmts.push(tep_compiler::mir::Instruction {
        span,
        kind: Op::Set(
            Place::new(local_id),
            Rvalue::Constant(tep_compiler::mir::Constant::Int(42)),
        ),
    });
    body.blocks[0].stmts.push(tep_compiler::mir::Instruction {
        span,
        kind: Op::Set(
            Place::new(ref_id),
            Rvalue::Borrow(false, Place::new(local_id)),
        ),
    });
    body.blocks[0].term = tep_compiler::mir::Term::Return(ref_id);
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(err.message.contains("stale view"), "{err:?}");
}

#[test]
fn corrupted_drop_flag_and_virtual_signature() {
    let mut p = compile("fn main():\n    let s = String.from(\"hi\")");
    let body = p.functions.get_mut("main").unwrap();
    let span = body.locals[0].span;
    body.blocks[0].stmts.push(tep_compiler::mir::Instruction {
        span,
        kind: Op::Flag(999, true),
    });
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(err.message.contains("drop flag"), "{err:?}");

    let src = r#"trait Bump:
    fn bump(&mut self, n: i32)
struct Counter:
    val: i32
impl Bump for Counter:
    fn bump(&mut self, n: i32):
        self.val += n
fn call_it(x: &mut dyn Bump):
    x.bump(5)
fn main():
    var c = Counter(val=1)
    call_it(&mut c)
    print(c.val)"#;
    let mut p2 = compile(src);
    let body2 = p2.functions.get_mut("call_it").unwrap();
    for inst in &mut body2.blocks[0].stmts {
        if let Op::Set(_, Rvalue::Virtual(_, args)) = &mut inst.kind {
            args.truncate(1);
        }
    }
    let err2 = interpret(&p2, 10_000).unwrap_err();
    assert!(
        err2.message.contains("invalid indirect call signature"),
        "{err2:?}"
    );

    // Calling `&mut self` virtual method through a shared `&dyn Bump` must fail.
    let mut p3 = compile(src);
    for inst in &mut p3.functions.get_mut("main").unwrap().blocks[0].stmts {
        if let Op::Set(_, Rvalue::Object(m, _, _)) = &mut inst.kind {
            *m = false;
        }
    }
    let err3 = interpret(&p3, 10_000).unwrap_err();
    assert!(err3.message.contains("shared loan"), "{err3:?}");
}

#[test]
fn corrupted_box_move_revokes_inner_loan_and_swap_alias() {
    let mut p = compile("fn main():\n    let b = Box.new(7)\n    let r = &*b\n    print(*r)");
    let body = p.functions.get_mut("main").unwrap();
    let b = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("b"))
        .unwrap();
    let span = body.locals[b].span;
    let moved = body.locals.len();
    body.locals.push(body.locals[b].clone());
    // Move `b` before `print(*r)` executes.
    let r = body
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("r"))
        .unwrap();
    let pos = body.blocks[0]
        .stmts
        .iter()
        .position(|s| matches!(&s.kind, Op::Set(dst, _) if dst.base == r))
        .unwrap();
    body.blocks[0].stmts.insert(
        pos + 1,
        tep_compiler::mir::Instruction {
            span,
            kind: Op::Set(Place::new(moved), Rvalue::Read(Place::new(b))),
        },
    );
    let err = interpret(&p, 10_000).unwrap_err();
    assert!(err.message.contains("active loan"), "{err:?}");

    // Corrupted aliased swap.
    let mut p2 =
        compile("fn main():\n    var a = 1\n    var b = 2\n    core.mem.swap(&mut a, &mut b)");
    let body2 = p2.functions.get_mut("main").unwrap();
    let a = body2
        .locals
        .iter()
        .position(|l| l.name.as_deref() == Some("a"))
        .unwrap();
    for inst in &mut body2.blocks[0].stmts {
        if let Op::Set(_, Rvalue::Borrow(true, pl)) = &mut inst.kind {
            pl.base = a;
        }
    }
    let err2 = interpret(&p2, 10_000).unwrap_err();
    assert!(err2.message.contains("active loan"), "{err2:?}");
}

#[test]
fn box_dyn_trait_vec_into_iter_and_from_utf8() {
    let src = r#"trait Shape:
    fn area(&self) -> f64

struct Rect:
    w: f64
    h: f64

impl Drop for Rect:
    fn drop(&mut self):
        print("drop-rect")

impl Shape for Rect:
    fn area(&self) -> f64:
        return self.w * self.h

struct Unit:
    n: f64

impl Shape for Unit:
    fn area(&self) -> f64:
        return self.n

fn show(s: &dyn Shape):
    print(s.area())

fn main():
    let b: Box[dyn Shape] = Box.new(Rect(w=3.0, h=4.0))
    show(&b)
    let r = Box.new(Unit(n=5.0))
    let mut_or_not: Box[dyn Shape] = r
    var items: Vec[Box[dyn Shape]] = []
    items.push(b)
    items.push(mut_or_not)
    for item in items.iter():
        print(item.area())
    var cur = VecIntoIter.new([String.from("a"), String.from("b"), String.from("c")])
    print(cur.len())
    print(cur.next().expect("first"))
    print(cur.next_back().expect("last"))
    print(cur.len())
    drop(cur)
    let ok = String.from_utf8([104, 105, 33])
    print(ok.expect("utf8"))
    let bad = String.from_utf8([0xC0, 0xAF])
    print(bad.is_err())
"#;
    let p = compile(src);
    let out = interpret(&p, 200_000).unwrap();
    assert_eq!(out.stdout, "12\n12\n5\n3\na\nc\n1\nhi!\ntrue\ndrop-rect\n");
    assert_eq!(out.destructors, ["Rect.__drop"]);
    assert_eq!(out.allocations, out.frees);
}

#[test]
fn dyn_trait_with_borrowed_input_parameters() {
    let src = r#"trait Sink:
    fn write_bytes(&mut self, data: &[u8]) -> usize
    fn label(&self, tag: &str) -> usize

struct Counting:
    total: usize

impl Sink for Counting:
    fn write_bytes(&mut self, data: &[u8]) -> usize:
        self.total += data.len()
        return data.len()
    fn label(&self, tag: &str) -> usize:
        return tag.len() + self.total

fn feed(s: &mut dyn Sink, buf: &[u8]) -> usize:
    return s.write_bytes(buf) + s.label("ok")

fn main():
    var c = Counting(total=0)
    let b: [u8; 3] = [1, 2, 3]
    print(feed(&mut c, &b))
"#;
    let p = compile(src);
    let out = interpret(&p, 100_000).unwrap();
    assert_eq!(out.stdout, "8\n");
}

#[test]
fn explicit_storage_tracks_identity_bounds_and_initialized_bytes() {
    // Deliberately invalid operations run only in the Rust interpreter.
    for (body, error) in [
        ("ptr.read(p)", "uninitialized byte"),
        ("ptr.read(ptr.add(p, 8))", "outside allocation"),
        ("ptr.deallocate(ptr.add(p, 1))", "original allocation base"),
        ("ptr.deallocate(p)\nptr.deallocate(p)", "already released"),
        ("ptr.deallocate(p)\nptr.read(p)", "released allocation"),
        (
            "let addr = ptr.address(p)\nlet q: *const u8 = ptr.from_addr(addr)\nptr.read(q)",
            "no allocation provenance",
        ),
        (
            "let q: *const u32 = ptr.cast(ptr.add(p, 1))\nptr.read(q)",
            "misaligned",
        ),
        (
            "ptr.fill(p, 1, 8)\nptr.copy(p, ptr.add(p, 1), 4)",
            "overlapping copy",
        ),
        ("ptr.fill(p, 1, 8)", "unreleased storage"),
    ] {
        let src = format!(
            "import core.ptr\nfn main():\n    let p = ptr.allocate(8, 8)\n    unsafe:\n        {}",
            body.replace('\n', "\n        ")
        );
        let problem = interpret(&compile(&src), 10_000).unwrap_err();
        assert!(problem.message.contains(error), "{body} {problem:?}");
    }
}
