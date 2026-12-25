use std::process::{Command, Output};
use tep_compiler::{Config, Program, check, interpreter::interpret};
use tep_frontend::{Sources, parser::frontend};
use tep_llvm::{Artifact, compile, llvm_ir};

fn lower(src: &str) -> (Program, String) {
    let mut sources = Sources::default();
    sources.add("removal.tep", src);
    let (module, errors) = frontend(&sources[0]);
    assert!(errors.is_empty(), "{errors:?}");
    let program = check(module, Config::default()).unwrap();
    let ir = llvm_ir(&program, &sources).unwrap();
    assert!(!ir.contains("@tep_rt_remove("));
    (program, ir)
}

fn execute(ir: &str, profile: &str) -> Output {
    // A concurrent fork can briefly inherit the writable descriptor used
    // to copy an executable, making its immediate exec fail with ETXTBSY.
    static NATIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = NATIVE.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("removal");
    compile(ir, &bin, Artifact::Executable, profile).unwrap();
    Command::new(bin)
        .current_dir(dir.path())
        .env_clear()
        .output()
        .unwrap()
}

#[test]
fn extractions_transfer_each_owner_once() {
    let (program, ir) = lower(
        r#"@align(16)
struct Ticket:
    id: u8

impl Drop for Ticket:
    fn drop(&mut self):
        print(self.id)

struct Empty:
    token: ()

impl Drop for Empty:
    fn drop(&mut self):
        print("zero")

fn release[T](items: &mut Vec[T], i: usize):
    drop(items.swap_remove(i))

fn main():
    var v: Vec[Ticket] = [Ticket(id=1), Ticket(id=2), Ticket(id=3), Ticket(id=4), Ticket(id=5)]
    release(&mut v, 1)
    drop(v.remove(0))
    release(&mut v, 2)
    drop(v.pop())
    assert(v.len() == 1 and v[0].id == 5)
    var units: Vec[Empty] = [Empty(token=()), Empty(token=()), Empty(token=())]
    release(&mut units, 1)
    drop(units.remove(1))
    drop(units.pop())
    assert(units.pop().is_none())
    var empty: Vec[Ticket] = []
    assert(empty.pop().is_none())
"#,
    );
    assert!(ir.contains("@llvm.memmove."));
    assert!(ir.contains("@llvm.memcpy."));
    let expected = interpret(&program, 100_000).unwrap();
    assert_eq!(expected.stdout, "2\n1\n4\n3\nzero\nzero\nzero\n5\n");
    for mode in ["dev", "release"] {
        let output = execute(&ir, mode);
        assert!(output.status.success(), "{:?}", output.stderr);
        assert_eq!(output.stdout, expected.stdout.as_bytes());
    }
}

#[test]
fn failed_remove_preserves_the_call_site() {
    for (op, index) in [("remove", "2"), ("swap_remove", "usize.MAX")] {
        let (program, ir) = lower(&format!(
            "fn main():\n    var v: Vec[usize] = [1, 2]\n    print(v.{op}({index}))\n"
        ));
        let expected = interpret(&program, 100_000).unwrap_err();
        assert_eq!(expected.message, "index out of bounds");
        for mode in ["dev", "release"] {
            let output = execute(&ir, mode);
            assert!(!output.status.success());
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("removal.tep:3:"), "{error}");
            assert!(error.contains(&expected.message), "{error}");
        }
    }
}

#[test]
fn freshly_initialized_storage_is_independent() {
    let (program, ir) = lower(
        r#"fn main():
    var xs: Vec[usize] = [1, 2, 3, 4, 5]
    var copy = xs.clone()
    xs[0] = 9
    copy[1] = 8
    assert(copy[0] == 1 and xs[1] == 2)
    print(copy.len())
    print(copy.capacity())
    var text = String.from("🐍λ")
    var next = text.clone()
    next.push_str("!")
    print(text.as_str())
    print(next.as_str())
    let empty = String.from("")
    assert(empty.clone().is_empty())
    let units: Vec[()] = [(), (), ()]
    assert(units.len() == 3)
    let none: Vec[usize] = []
    assert(none.clone().is_empty())
"#,
    );
    assert!(!ir.contains("@tep_rt_append("));
    let expected = interpret(&program, 100_000).unwrap();
    for mode in ["dev", "release"] {
        let output = execute(&ir, mode);
        assert!(output.status.success(), "{:?}", output.stderr);
        assert_eq!(output.stdout, expected.stdout.as_bytes());
    }
}
