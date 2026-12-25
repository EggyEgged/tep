use tep_compiler::{Config, Layer, Program, check, interpreter::interpret};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(source: &str, layer: Layer) -> Result<Program, Diagnostic> {
    let (module, errors) = frontend(&Source::new(0, "derive.tep", source));
    if let Some(error) = errors.into_iter().next() {
        return Err(error);
    }
    check(
        module,
        Config {
            layer,
            executable: false,
            ..Config::default()
        },
    )
    .map_err(|mut errors| errors.remove(0))
}

#[test]
fn scalar_derives_need_no_heap_and_unused_methods_are_pruned() {
    let empty = compile("fn probe():\n    pass", Layer::Core).unwrap();
    assert_eq!(empty.functions.len(), 1);
    let program = compile(
        r#"
@derive(Copy, Clone, Default, Eq, Ord, Hash)
struct Point:
    x: i16
    y: u32 = 5

fn main():
    let a = Point.default()
    let b = a
    let c = b.clone()
    assert(a.equals(&c))
    assert(a.hash() == b.hash())
    assert(a.y == 5 and b.x == 0)
    let d = Point(x=1, y=0)
    assert(c.less(&d))
    assert(not d.less(&a))
"#,
        Layer::Core,
    )
    .unwrap();
    interpret(&program, 10000).unwrap();
}

#[test]
fn generic_bounds_and_enum_order() {
    let program = compile(
        r#"
@derive(Debug, Display, Eq, Clone, Ord, Hash)
enum Packet[T]:
    Data(T, u32)
    End

fn report[T: Display](value: &T):
    print(value)

fn main():
    let a = Packet.Data(String.from("a"), 3)
    let b = a.clone()
    let c = Packet.Data(String.from("a"), 5)
    let end: Packet[String] = Packet.End
    assert(a.equals(&b))
    assert(a.hash() == b.hash())
    assert(a.less(&c) and c.less(&end))
    assert(not a.equals(&end))
    report(&a)
    print(b.debug())
    print(f"{end}")
"#,
        Layer::Std,
    )
    .unwrap();
    assert_eq!(
        interpret(&program, 10000).unwrap().stdout,
        "Packet.Data(a, 3)\nPacket.Data(a, 3)\nPacket.End\n"
    );
}

#[test]
fn derivation_is_checked_and_diagnostics_target_the_declaration() {
    for (source, message) in [
        (
            "@derive(Copy)\nstruct S:\n    field: String",
            "Copy requires",
        ),
        (
            "@derive(Copy)\nstruct S:\n    f: i32\nimpl Drop for S:\n    fn drop(&mut self):\n        pass",
            "Copy requires",
        ),
        (
            "@derive(Eq)\nstruct S:\n    field: f64",
            "does not implement",
        ),
        (
            "@derive(Ord, Ord)\nstruct S:\n    x: i32",
            "duplicate derive",
        ),
        ("@derive(Missing)\nstruct S:\n    x: i32", "unknown derive"),
        (
            "@derive(Serialize)\nstruct S:\n    x: i32",
            "import std.json",
        ),
        (
            "@derive(Eq)\nstruct S:\n    x: i32\nimpl Eq for S:\n    fn equals(&self, b: &S) -> bool:\n        return false",
            "overlapping implementations",
        ),
        ("@derive(Default)\nunion U:\n    x: u32", "cannot derive"),
    ] {
        let err = compile(source, Layer::Std).unwrap_err();
        assert!(err.message.contains(message), "{err:?}");
        assert_eq!(err.span.file, 0);
        assert!(err.span.end <= source.len());
    }
}

#[test]
fn generic_copy_is_conditional_and_drop_remains_exclusive() {
    let source = r#"
@derive(Copy, Clone, Default)
struct Wrapper[T]:
    value: T

fn repeat[T: Copy](item: Wrapper[T]) -> (Wrapper[T], Wrapper[T]):
    return (item, item)

fn main():
    let start: Wrapper[u32] = Wrapper.default()
    let (a, b) = repeat(start)
    assert(start.value == 0 and a.value == b.value)
    let owned = Wrapper(value=String.from("owned"))
    let independent = owned.clone()
    assert(independent.value.as_str() == owned.value.as_str())
"#;
    interpret(&compile(source, Layer::Std).unwrap(), 10000).unwrap();
    let moved = source.replace("owned.clone()", "owned");
    let error = compile(&moved, Layer::Std).unwrap_err();
    assert!(error.message.contains("moved"), "{error:?}");
    for bad in [
        "@derive(Copy)\nstruct Wrapper[T]:\n    item: T\n    tail: String",
        "@derive(Copy)\nstruct Wrapper[T]:\n    item: T\nimpl[T] Drop for Wrapper[T]:\n    fn drop(&mut self):\n        pass",
    ] {
        assert!(
            compile(bad, Layer::Std)
                .unwrap_err()
                .message
                .contains("Copy requires")
        );
    }
}
