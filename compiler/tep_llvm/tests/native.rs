use std::process::Command;
use tep_compiler::{Config, Program, check, interpreter::interpret};
use tep_frontend::{Sources, parser::frontend};
use tep_llvm::{Artifact, compile, llvm_ir};
fn program(text: &str) -> (Program, String) {
    let mut sources = Sources::default();
    sources.add("fixture.tep", text);
    let (m, e) = frontend(&sources[0]);
    assert!(e.is_empty(), "{e:?}");
    let p = check(m, Config::default()).unwrap();
    let ir = llvm_ir(&p, &sources).unwrap();
    (p, ir)
}
fn run(ir: &str, profile: &str) -> std::process::Output {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture");
    compile(ir, &path, Artifact::Executable, profile).unwrap();
    let bin = std::fs::read(&path).unwrap();
    assert_eq!(&bin[..4], b"\x7fELF");
    Command::new(path)
        .env_clear()
        .current_dir(dir.path())
        .output()
        .unwrap()
}
#[test]
fn differential() {
    for (text, expected, status) in [
        (
            include_str!("../../../examples/hello.tep"),
            "Hello, world!\n",
            0,
        ),
        (include_str!("../../../examples/add.tep"), "42\n", 0),
        (
            include_str!("../../../examples/evens.tep"),
            "0\n2\n4\n6\n8\n",
            0,
        ),
        (
            include_str!("../../../tests/runtime/scalar.tep"),
            "55\nfalse\ntrue\n20\n-128\n340282366920938463463374607431768211455\n😀\nzero\0byte\ntrue\n-1\n-2\n1.5\ntrue\n",
            17,
        ),
    ] {
        let (p, ir) = program(text);
        let output = interpret(&p, 100000).unwrap();
        assert_eq!(output.stdout, expected);
        assert_eq!(output.status, status);
        for profile in ["dev", "release"] {
            let child = run(&ir, profile);
            assert_eq!(child.status.code(), Some(status), "{:?}", child.stderr);
            assert_eq!(child.stdout, expected.as_bytes());
            assert!(child.stderr.is_empty());
        }
    }
}
#[test]
fn panics_are_checked_in_all_profiles() {
    for (stmt, message) in [
        ("let x: u8 = 250\n    print(x + 10)", "integer overflow"),
        ("let x: i8 = -128\n    print(x % -1)", "integer overflow"),
        ("let x: i8 = -128\n    print(x / -1)", "integer overflow"),
        ("print(1 / 0)", "division by zero"),
        ("print(1 << 32)", "shift count out of range"),
        ("assert(false)", "assertion failed"),
    ] {
        let (p, ir) = program(&format!("fn main():\n    {stmt}"));
        assert_eq!(interpret(&p, 10000).unwrap_err().message, message);
        for profile in ["dev", "release"] {
            let child = run(&ir, profile);
            let error = String::from_utf8_lossy(&child.stderr);
            assert!(!child.status.success());
            assert!(
                error.contains(message) && error.contains("fixture.tep:"),
                "{profile} {error}"
            );
        }
    }
}

#[test]
fn aggregates_and_lifetimes() {
    for (src, expected) in [
        (
            include_str!("../../../examples/points.tep"),
            "true\n8\n1\n30\n5\n4\n255\n250\n",
        ),
        (
            include_str!("../../../examples/slices.tep"),
            "100\n186\n0\n",
        ),
        (
            include_str!("../../../examples/generic.tep"),
            "5\nfalse\n42\nhello\n42\n",
        ),
        (
            include_str!("../../../examples/constants.tep"),
            "4\n4\n254\n-128\ntrue\n",
        ),
        (
            include_str!("../../../tests/runtime/guard.tep"),
            "still owned\n",
        ),
        (
            include_str!("../../../examples/checked.tep"),
            "4\ntrue\n255\n-64\ntrue\ncaf\né\n97\n21\n2\nAda\ntrue\nevaluated\nchosen\n",
        ),
        (
            include_str!("../../../tests/runtime/watch.tep"),
            "observed\nobserved!\n",
        ),
        (
            include_str!("../../../examples/layout.tep"),
            "8\n4\n0\n4\n6\n128\n",
        ),
        (
            include_str!("../../../examples/conversions.tep"),
            "255\n-12\noutside\n🐍\n-2147483648\n2147483647\n-3\n",
        ),
        (include_str!("../../../examples/first_even.tep"), "18\n"),
        (
            include_str!("../../../examples/switch.tep"),
            "rising\n5\nfalling\n8\n",
        ),
        (include_str!("../../../examples/decoder.tep"), "9\n8\n"),
        (
            include_str!("../../../examples/outcomes.tep"),
            "invalid\ninvalid\ntwo\n4\n6\n1\ntrue\n",
        ),
        (
            include_str!("../../../examples/cleanup.tep"),
            "3\n2\n1\n9\n3\n1\nreturned\n2\n",
        ),
        (
            include_str!("../../../tests/runtime/drop.tep"),
            "7\n6\n2\n1\n3\n4\n5\n8\n9\n10\n11\n12\n13\n",
        ),
    ] {
        let (p, ir) = program(src);
        let trace = interpret(&p, 100_000).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
        assert_eq!(trace.allocations, trace.frees);
        assert_eq!(trace.status, 0);
        assert!(trace.stderr.is_empty());
        assert_eq!(trace.stdout, expected, "{src}");
        for profile in ["dev", "release"] {
            let child = run(&ir, profile);
            assert_eq!(
                child.status.code(),
                Some(0),
                "{profile} {}",
                String::from_utf8_lossy(&child.stderr)
            );
            assert_eq!(child.stdout, expected.as_bytes(), "{profile} {src}");
        }
    }
}
#[test]
fn bounds_panics() {
    for (expr, what) in [
        ("a[2]", "index"),
        ("&a[2..1]", "slice"),
        ("&a[1..3]", "slice"),
    ] {
        let (p, ir) = program(&format!(
            "fn main():\n    let a: [i32; 2] = [0, 1]\n    let _ = {expr}"
        ));
        assert!(interpret(&p, 100_000).unwrap_err().message.contains(what));
        for profile in ["dev", "release"] {
            let output = run(&ir, profile);
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains(what));
        }
    }
}

#[test]
fn first_program_guide() {
    let doc = include_str!("../../../docs/guide/first-program.md");
    let cases: Vec<_> = doc
        .split("\u{60}\u{60}\u{60}tep\n")
        .skip(1)
        .map(|s| s.split("\u{60}\u{60}\u{60}").next().unwrap())
        .collect();
    let expected = [
        "hello, tep\n",
        "3 books cost 36\n",
        "below\nbelow\nzero\nabove\nabove\n",
        "70\n4\n",
        "100\n",
        "2\n",
        "first 4, last 36\n",
    ];
    assert_eq!(cases.len(), expected.len());
    for (src, expect) in cases.into_iter().zip(expected).chain([(
        include_str!("../../../examples/buffers.tep"),
        "Ada\nAda\nhello Lin\nλ🐍!\n7\n2\nbox\n",
    )]) {
        let (p, ir) = program(src);
        let trace = interpret(&p, 100_000).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
        assert_eq!(trace.stdout, expect, "{src}");
        for profile in ["dev", "release"] {
            let child = run(&ir, profile);
            assert!(
                child.status.success(),
                "{}",
                String::from_utf8_lossy(&child.stderr)
            );
            assert_eq!(child.stdout, expect.as_bytes())
        }
    }
}

#[test]
fn failed_expect_reports_its_invariant() {
    let (_, ir) = program(
        "fn main():\n    let a: [i32; 1] = [1]\n    print(*a.get(2).expect(\"missing third item\"))",
    );
    for profile in ["dev", "release"] {
        let out = run(&ir, profile);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("missing third item"));
    }
}

#[test]
fn next_milestone_differential() {
    for (src, want) in [
        (
            include_str!("../../../examples/nested_regions.tep"),
            "20\n10\n10\n22\n",
        ),
        (
            include_str!("../../../examples/cursor.tep"),
            "1\n2\n3\n4\none\n5\n6\n7\n1\nlast\n",
        ),
        (
            include_str!("../../../examples/borrowed_generics.tep"),
            "34\n13\n",
        ),
        (
            include_str!("../../../examples/paired.tep"),
            "true\n11\n22\ntaken\n0\n",
        ),
        (
            include_str!("../../../examples/text.tep"),
            "4\né\none /  / é / \n-é-a-\n1\n",
        ),
        (include_str!("../../../examples/regions.tep"), "18\n25\n"),
        (include_str!("../../../examples/split.tep"), "14\n11\n"),
        (
            include_str!("../../../examples/impl.tep"),
            "20\n2\nnew\n7\n",
        ),
        (include_str!("../../../examples/associated.tep"), "23\n23\n"),
        (
            include_str!("../../../examples/functions.tep"),
            "15\n50\n42\n3\n5\n42\n",
        ),
        (
            include_str!("../../../examples/closures.tep"),
            "42\n21\n15\n10\n9\n",
        ),
        (
            include_str!("../../../examples/capture.tep"),
            "tep!?\n5\n5\nmoved\n",
        ),
        (include_str!("../../../examples/dispatch.tep"), "20\n9\n"),
        (
            include_str!("../../../examples/iterator.tep"),
            "3\n2\n0\n18\n",
        ),
        (
            include_str!("../../../examples/chains.tep"),
            "60\n9\n5\ntrue\ntrue\n0\n2\n1\n3\n2\n4\n3\n",
        ),
        (
            include_str!("../../../examples/functional.tep"),
            "10\n14\n42\n8\n11\n13\ntwo\none\n",
        ),
        (
            include_str!("../../../examples/growth.tep"),
            "2\nleft\nright\n0\ntrue\ntrue\ntrue\n",
        ),
        (
            include_str!("../../../tests/runtime/failure.tep"),
            "inserted\n37\n",
        ),
        (
            "fn main():\n    for word in [String.from(\"one\"), String.from(\"two\")]:\n        print(word)\n        break\n    let empty: Vec[i32] = []\n    print(empty.into_iter().sum())\n    print([1].into_iter().take(0).count())",
            "one\n0\n0\n",
        ),
    ] {
        let (p, ir) = program(src);
        let trace = interpret(&p, 200_000).unwrap_or_else(|e| panic!("{src} {e:?}"));
        assert_eq!(trace.allocations, trace.frees);
        assert_eq!(trace.stdout, want, "{src}");
        assert!(trace.stderr.is_empty());
        assert_eq!(trace.status, 0);
        for profile in ["dev", "release"] {
            let native = run(&ir, profile);
            assert!(native.status.success(), "{src} {:?}", native.stderr);
            assert_eq!(native.stdout, want.as_bytes(), "{src}");
            assert!(native.stderr.is_empty());
        }
    }
}

#[test]
fn indirect_calls_and_stack_environments() {
    let (_, ir) = program(include_str!("../../../examples/dispatch.tep"));
    assert!(ir.contains("@tep.vtable.Shape.Rectangle = private constant"));
    assert!(ir.contains("call double %"));
    assert!(!ir.contains("call i32 @tep_rt_buffer"));
    let (_, ir) = program(include_str!("../../../examples/functions.tep"));
    assert!(ir.contains("call i32 %"));
    let (p, ir) = program(include_str!("../../../examples/closures.tep"));
    assert_eq!(interpret(&p, 100000).unwrap().allocations, 0);
    assert!(!ir.contains("call i32 @tep_rt_buffer"));
    assert!(ir.contains("__closure_"));
    let (p, _) = program("fn main():\n    print([1, 2, 3].into_iter().map(|x| x + 1).sum())");
    assert_eq!(interpret(&p, 100000).unwrap().allocations, 1);
}

#[test]
fn invalid_split_panics() {
    let (p, ir) = program("fn main():\n    var a=[1,2]\n    let _=a.split_at_mut(3)");
    assert!(interpret(&p, 100000).unwrap_err().message.contains("split"));
    for profile in ["dev", "release"] {
        let out = run(&ir, profile);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("slice split out of bounds"));
    }
}

#[test]
fn capture_cleanup_and_mutable_dispatch() {
    let src = r#"struct Log:
    id: i32

impl Drop for Log:
    fn drop(&mut self):
        print(self.id)

trait Update:
    fn increase(&mut self, n: i32)

impl Update for Log:
    fn increase(&mut self, n: i32):
        self.id += n

fn change(t: &mut dyn Update):
    t.increase(10)

fn run[F: FnMut[char, ()]](f: F):
    var write = f
    write('a')
    write('b')

fn main():
    var s = String.new()
    run(|c| s.push(c))
    print(s)
    var a = Log(id=1)
    change(&mut a)
    let b = Log(id=2)
    let read = move || a.id + b.id
    print(read())
    print(read())
"#;
    let (p, ir) = program(src);
    let out = interpret(&p, 100000).unwrap();
    assert_eq!(out.stdout, "ab\n13\n13\n11\n2\n");
    assert_eq!(out.destructors.len(), 2);
    for mode in ["dev", "release"] {
        let child = run(&ir, mode);
        assert!(child.status.success());
        assert_eq!(child.stdout, out.stdout.as_bytes());
    }
}

#[test]
fn push_spare_capacity_relocation_and_zero_stride() {
    let (p, ir) = program(
        "import core.ptr

struct Ticket:
    id: usize

impl Drop for Ticket:
    fn drop(&mut self):
        print(self.id)

fn main():
    var tickets: Vec[Ticket] = Vec.with_capacity(2)
    var units: Vec[()] = []
    for i in 0..9:
        units.push(())
        tickets.push(Ticket(id=i))
    assert(units.len() == 9 and tickets.len() == 9)
    for i in 0..tickets.len():
        assert(tickets[i].id == i)
    print(tickets.capacity())
    unsafe:
        let base = ptr.allocate(2, 8)
        assert(not base.is_null())
        ptr.fill(base, 42, 1)
        ptr.copy(ptr.add(base, 1), base, 1)
        assert(ptr.read(ptr.add(base, 1)) == 42)
        ptr.deallocate(base)
",
    );
    assert!(ir.contains("@tep_rt_reserve("));
    assert!(ir.contains("@llvm.memcpy.p0.p0.i64("));
    let expected = interpret(&p, 100000).unwrap();
    for mode in ["dev", "release"] {
        let output = run(&ir, mode);
        assert!(output.status.success(), "{:?}", output.stderr);
        assert_eq!(output.stdout, expected.stdout.as_bytes());
    }
}
