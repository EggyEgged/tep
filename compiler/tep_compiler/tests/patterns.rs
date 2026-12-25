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

#[test]
fn generic_impl_matching_coherence_and_projections() {
    let ok = |src: &str| {
        let (m, errors) = frontend(&Source::new(0, "test", src));
        assert!(errors.is_empty(), "{src} {errors:?}");
        check(
            m,
            Config {
                executable: false,
                ..Config::default()
            },
        )
        .unwrap_or_else(|e| panic!("{src} {e:?}"));
    };
    // Specialized, repeated, generic container, primitive, tuple, ref, and blanket impls.
    ok(r#"trait Tag:
    fn tag(&self) -> i32

trait Double:
    fn double(&self) -> i32

impl[T: Tag] Double for T:
    fn double(&self) -> i32:
        return self.tag() * 2

struct Pair[A, B]:
    a: A
    b: B

impl Tag for Pair[i32, i32]:
    fn tag(&self) -> i32:
        return 1

impl Tag for Pair[bool, bool]:
    fn tag(&self) -> i32:
        return 2

impl Tag for i32:
    fn tag(&self) -> i32:
        return *self

impl[T] Tag for Box[T]:
    fn tag(&self) -> i32:
        return 3

impl[T] Tag for Vec[T]:
    fn tag(&self) -> i32:
        return 4

fn use_all():
    let p1 = Pair(a=1, b=2)
    let p2 = Pair(a=true, b=false)
    print(p1.tag())
    print(p2.tag())
    print(p1.double())
    print(Tag.tag(&42))
    let b = Box.new(9)
    print(b.tag())
    let v = [1, 2]
    print(v.tag())"#);

    // Repeated parameter impl (disjoint from specialized Pair[i32, bool]).
    ok(r#"trait Same:
    fn kind(&self) -> i32
struct Pair[A, B]:
    a: A
    b: B
impl[T] Same for Pair[T, T]:
    fn kind(&self) -> i32:
        return 10
impl Same for Pair[i32, bool]:
    fn kind(&self) -> i32:
        return 20
fn run():
    print(Pair(a=1, b=2).kind())
    print(Pair(a=1, b=true).kind())"#);

    // Overlapping specialized and generic impls -> E0502 pointing to both, no __impl leak.
    let e = reject(
        "E0502",
        r#"trait W:
    fn w(&self) -> i32
struct Pair[A, B]:
    a: A
    b: B
impl[A, B] W for Pair[A, B]:
    fn w(&self) -> i32:
        return 1
impl W for Pair[i32, i32]:
    fn w(&self) -> i32:
        return 2"#,
    );
    assert_eq!(e.labels.len(), 1);
    assert!(!e.message.contains("__impl"));

    // Overlapping blanket and concrete impl -> E0502.
    reject(
        "E0502",
        r#"trait A:
    fn a(&self)
trait B:
    fn b(&self)
impl[T: A] B for T:
    fn b(&self):
        pass
struct S:
    n: i32
impl B for S:
    fn b(&self):
        pass"#,
    );

    // Ambiguity diagnostic E0503 never leaks __impl.
    let amb = reject(
        "E0503",
        r#"trait A:
    fn f(&self) -> i32
trait B:
    fn f(&self) -> i32
impl A for i32:
    fn f(&self) -> i32:
        return 1
impl B for i32:
    fn f(&self) -> i32:
        return 2
fn run():
    print(42.f())"#,
    );
    assert_eq!(amb.labels.len(), 2);
    assert!(amb.labels.iter().all(|(_, m)| !m.contains("__impl")));

    // Associated types on impl type params (`T.Item`), T.assoc_fn(), and generic T: Iterator.
    ok(r#"trait Source:
    type Item
    fn get(&self) -> Self.Item

struct Wrap[T]:
    inner: T

impl[T: Source] Source for Wrap[T]:
    type Item = T.Item
    fn get(&self) -> T.Item:
        return self.inner.get()

trait Default:
    fn default() -> Self

fn make[T: Default]() -> T:
    return T.default()

fn drain[T: Iterator](it: T):
    for _ in it:
        pass"#);

    // Disambiguated associated types across two traits on the same param.
    ok(r#"trait A:
    type Item
trait B:
    type Item
fn both[T: A[Item=i32] + B[Item=bool]](x: T):
    pass"#);

    // Multi-level raw pointers in C FFI and core.ptr helpers.
    let (m, errors) = frontend(&Source::new(
        0,
        "ffi.tep",
        r#"import core.ptr
@repr(C)
struct Handle:
    id: i32
extern "C" fn open_db(out: *mut *mut Handle) -> i32
fn run():
    let p: *const i32 = ptr.null()
    let pm: *mut i32 = ptr.null_mut()
    let x = 7
    let rp: *const i32 = ptr.from_ref(&x)
    let pa: *const i32 = ptr.from_addr(0)
    unsafe:
        let _ = ptr.read(rp)
        let _ = ptr.add(rp, 0)
    print(p.is_null() and pm.is_null() and pa.is_null())"#,
    ));
    assert!(errors.is_empty(), "{errors:?}");
    check(
        m,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap();

    // ptr.read and ptr.add still require unsafe.
    reject(
        "E0601",
        "import core.ptr\nfn bad():\n    let p: *const i32 = ptr.null()\n    let _ = ptr.read(p)",
    );
    reject(
        "E0601",
        "import core.ptr\nfn bad():\n    let p: *const i32 = ptr.null()\n    let _ = ptr.add(p, 1)",
    );

    // Orphan rule rejects uncovered type param on foreign trait.
    let (m_orphan, errs) = frontend(&Source::new(
        0,
        "orphan.tep",
        "impl[T] Iterator for Box[T]:\n    type Item = T\n    fn next(&mut self) -> Option[T]:\n        return None",
    ));
    assert!(errs.is_empty());
    let mut packages = std::collections::BTreeMap::new();
    packages.insert(0, 1);
    let err = check(
        m_orphan,
        Config {
            executable: false,
            packages,
            ..Config::default()
        },
    )
    .unwrap_err();
    assert_eq!(err[0].code, "E0502", "{err:?}");
}

#[test]
fn special_storage_access_rules() {
    let word = "union Word:\n    x: u32\n    y: f32\n";
    for body in [
        "let v = Word(x=5)\n    print(v.y)",
        "var v = Word(x=5)\n    v.y = 2.0",
        "let Word(x=n, ..) = Word(x=5)",
    ] {
        reject("E0601", &format!("{word}fn f():\n    {body}"));
    }
    for body in [
        "let v = Word(x=1, y=2.0)",
        "let v = Word()",
        "let v = Word(x=5)\n    unsafe:\n        let address = &v.y",
    ] {
        reject("E0610", &format!("{word}fn f():\n    {body}"));
    }
    reject("E0610", "union Owner:\n    text: String\n    n: u8");
    reject(
        "E0610",
        "@packed\nstruct Packet:\n    x: u8\n    y: u64\nfn f(p: &Packet):\n    let r = &p.y",
    );
    reject(
        "E0610",
        "struct Bits:\n    n: u8: 3\nfn f(b: &mut Bits):\n    let r = &mut b.n",
    );
    reject(
        "E0401",
        "struct Bits:\n    n: u8: 3\nfn f():\n    var b = Bits(n=2)\n    drop(b)\n    b.n = 1",
    );
}

#[test]
fn invalid_representations() {
    for code in [
        "@align(0)\nstruct Bad:\n    n: u8",
        "@align(3)\nstruct Bad:\n    n: u8",
        "@align(32)\nstruct Bad:\n    n: u8",
        "@packed\n@align(2)\nstruct Bad:\n    n: u8",
        "struct Bad:\n    n: i8: 3",
        "struct Bad:\n    n: u8: 0",
        "struct Bad:\n    n: u8: 4\n    m: u8: 5",
        "struct Bad:\n    n: u8: 4\n    m: u16: 4",
        "enum Bad:\n    Unspecified = 7",
        "@repr(u8)\nenum Bad:\n    A = 255\n    B",
        "@repr(u8)\nenum Bad:\n    A = 5\n    B\n    C = 6",
        "@repr(u8)\nenum Bad:\n    A(i32) = 5",
    ] {
        reject("E0610", code);
    }
}

#[test]
fn opaque_c_handles_are_pointer_only() {
    for code in [
        "fn f(h: Handle):\n    pass",
        "fn f(h: &Handle):\n    pass",
        "fn f(h: *mut Handle):\n    unsafe:\n        let x = *h",
        "fn f(h: *mut Handle):\n    unsafe:\n        let x = ptr.add(h, 1)",
        "fn f():\n    let x = Handle()",
        "fn f():\n    print(size_of(Handle))",
        "struct Bad:\n    h: Handle",
    ] {
        reject(
            "E0610",
            &format!("import core.ptr\nopaque struct Handle\n{code}"),
        );
    }
    reject(
        "E0610",
        "@variadic\nextern \"C\" fn consume(n: usize)\nfn f():\n    unsafe:\n        consume(1, true)",
    );
    reject(
        "E0601",
        "@variadic\nextern \"C\" fn consume(n: usize)\nfn f():\n    consume(1, 1)",
    );
}
