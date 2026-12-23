use tep_compiler::{Config, check};
use tep_frontend::{Diagnostic, Source, parser::frontend};
fn reject(code: &str, src: &str) -> Diagnostic {
    let (m, errors) = frontend(&Source::new(0, "test", src));
    assert!(errors.is_empty(), "{src} {errors:?}");
    let err = check(
        m,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap_err()
    .remove(0);
    assert_eq!(err.code, code, "{err:?} {src}");
    err
}
#[test]
fn coverage() {
    let e = reject(
        "E0320",
        "fn f(x: Option[i32]):\n    match x:\n        case Some(n):\n            print(n)",
    );
    assert!(e.message.contains("None"));
    reject(
        "E0320",
        "fn f(x: bool):\n    match x:\n        case _ if true:\n            pass",
    );
    reject(
        "E0321",
        "fn f(x: bool):\n    match x:\n        case _:\n            pass\n        case true:\n            pass",
    );
    let e = reject(
        "E0320",
        "fn f(x: Option[Result[i32, i32]]):\n    match x:\n        case None:\n            pass\n        case Some(Ok(_)):\n            pass",
    );
    assert!(e.message.contains("Some(Err(_))"), "{e:?}");
    reject(
        "E0301",
        "fn f(x: Option[i32]):\n    match x:\n        case None | Some(n):\n            pass",
    );
    reject("E0320", "fn f(x: Option[i32]):\n    let Some(n) = x");
}
#[test]
fn outcome_contracts() {
    reject(
        "E0331",
        "fn f(x: Result[i32, u8]) -> Result[i32, i32]:\n    return Ok(x?)",
    );
    reject("E0331", "fn f(x: Option[i32]):\n    let n = x?");
    reject(
        "E0330",
        "fn operation() -> Result[(), i32]:\n    return Ok(())\nfn f():\n    operation()",
    );
}
#[test]
fn destructor_contracts() {
    reject(
        "E0501",
        "struct R:\n    x: i32\nimpl Drop for R:\n    fn drop(&self):\n        pass",
    );
    reject(
        "E0501",
        "struct R:\n    x: i32\nimpl Drop for R:\n    fn drop(&mut self):\n        pass\nimpl Copy for R:\n    pass",
    );
    reject(
        "E0401",
        "struct S:\n    x: i32\nstruct R:\n    s: S\nimpl Drop for R:\n    fn drop(&mut self):\n        pass\nfn f(r: R):\n    drop(r.s)",
    );
    reject(
        "E0411",
        "fn id(x: &i32) -> &i32:\n    return x\nfn f():\n    let r = id(&42)\n    print(r)",
    );
}

#[test]
fn unsafe_boundaries() {
    reject(
        "E0601",
        "unsafe fn bad(p: *const i32) -> i32:\n    return *p",
    );
    reject("E0610", "extern \"C\" fn bad(v: Vec[i32])");
    reject("E0610", "extern \"C\" fn bad(p: &i32)");
    reject(
        "E0601",
        "extern \"C\" fn imported()\nfn bad():\n    imported()",
    );
    reject("E0610", "extern \"C\" fn bad(x: bool) -> i32");
}

#[test]
fn bounds_and_coherence() {
    reject("E0301", "fn bad[T](x: T) -> T:\n    return x + x");
    reject(
        "E0501",
        "fn require[T: Copy](x: T):\n    pass\nfn f():\n    require(String.from(\"x\"))",
    );
    let duplicate = reject(
        "E0502",
        "trait Measure:\n    fn size(&self) -> usize\nstruct S:\n    n: usize\nimpl Measure for S:\n    fn size(&self) -> usize:\n        return self.n\nimpl Measure for S:\n    fn size(&self) -> usize:\n        return 0",
    );
    assert!(!duplicate.labels.is_empty());
}

#[test]
fn constant_errors() {
    reject(
        "E0301",
        "const N: usize = ITEMS\nconst ITEMS: [i32; N] = []",
    );
    reject("E0301", "type Items = [u8; SIZE]\nconst SIZE: Items = []");
    reject("E0301", "const A: i32 = B\nconst B: i32 = A");
    reject("E0301", "const N: u8 = 255 + 1");
    reject("E0301", "const N: i32 = 1 / 0");
    reject("E0301", "const N: bool = 1");
    reject("E0301", "const N: i32 = 1\nconst XS: [u8; N] = [1]");
}

#[test]
fn moved_destructor_requires_whole_initialization() {
    for (ty, field) in [("R", "s"), ("Outer", "inner.s")] {
        reject(
            "E0401",
            &format!(
                "struct R:\n    s: String\nimpl Drop for R:\n    fn drop(&mut self):\n        pass\nstruct Outer:\n    inner: R\nfn f(x: {ty}):\n    var y = x\n    drop(y)\n    y.{field} = String.from(\"oops\")"
            ),
        );
    }
}

#[test]
fn fallible_access_preserves_permissions() {
    reject(
        "E0402",
        "fn f():\n    let a = [10]\n    let slot = a.get_mut(0)",
    );
    reject(
        "E0410",
        "fn f():\n    var a = [10]\n    let slot = a.get(0)\n    a.push(20)\n    print(*slot.expect(\"first\"))",
    );
    reject(
        "E0410",
        "fn f():\n    var a = [10]\n    let slot = a.get_mut(0).expect(\"first\")\n    a[0] = 1\n    print(*slot)",
    );
    reject(
        "E0411",
        "fn f() -> Option[&'static str]:\n    let s = String.from(\"abc\")\n    return s.get_range(0..1)",
    );
    reject("E0301", "fn f():\n    let s = \"abc\".get_range(0)");
    reject("E0301", "fn f(x: u8, y: i8):\n    let n = x.checked_add(y)");
    reject(
        "E0301",
        "fn f(x: Option[i32]):\n    print(x.unwrap_or(false))",
    );
}

#[test]
fn layout_and_conversion_contracts() {
    reject("E0610", "@repr(C)\nstruct Bad:\n    text: String");
    reject("E0610", "@repr(C)\nstruct Bad:\n    values: [i32; 0]");
    reject(
        "E0610",
        "@repr(C)\nstruct R:\n    n: i32\nextern \"C\" fn bad(r: R)",
    );
    reject(
        "E0610",
        "struct R:\n    x: i32\nextern \"C\" fn bad(r: *mut R)",
    );
    reject(
        "E0301",
        "type Huge = [[[u64; 16777216]; 16777216]; 16777216]\nfn f():\n    let n = size_of(Huge)",
    );
    reject("E0301", "fn f():\n    let x = u8.try_from(1.5)");
    reject("E0301", "fn f(x: i32):\n    let c = char.from_u32(x)");
    reject("E0301", "fn f():\n    let y = align_of(1)");
    reject(
        "E0201",
        "struct A:\n    v: i32\nfn f():\n    let y = offset_of(A, missing)",
    );
}

#[test]
fn expanding_types_are_bounded() {
    reject("E0301", "struct Endless[T]:\n    next: Endless[(T, T)]");
    let deep = format!(
        "type Pair[T] = (T, T)\ntype Huge = {}i32{}",
        "Pair[".repeat(20),
        "]".repeat(20)
    );
    reject("E0301", &deep);
}

#[test]
fn core_layer_rejects_allocation_and_hosted_calls() {
    for source in [
        "fn main():\n    let x: Vec[i32] = []",
        "fn main():\n    let x = [1, 2]",
        "fn main():\n    print(1)",
        "fn main():\n    let x = String.from(\"a\")",
    ] {
        let (m, errors) = frontend(&Source::new(0, "core.tep", source));
        assert!(errors.is_empty());
        let err = check(
            m,
            Config {
                layer: tep_compiler::Layer::Core,
                ..Config::default()
            },
        )
        .unwrap_err();
        assert_eq!(err[0].code, "E0701", "{source} {err:?}");
    }
}
