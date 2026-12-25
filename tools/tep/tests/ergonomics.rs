//! Exercise the public command line, including expansion and formatting.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn tep(file: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(args)
        .arg(file)
        .output()
        .unwrap()
}

fn success(file: &Path, args: &[&str]) -> Vec<u8> {
    let result = tep(file, args);
    assert!(result.status.success(), "{args:?} {result:?}");
    result.stdout
}

fn compare(source: &str, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.tep");
    fs::write(&file, source).unwrap();
    success(&file, &["fmt"]);
    success(&file, &["fmt", "--check"]);
    for args in [&["interpret"][..], &["run"], &["run", "--release"]] {
        assert_eq!(success(&file, args), expected.as_bytes());
    }
    let expanded = success(&file, &["expand"]);
    assert!(!String::from_utf8_lossy(&expanded).contains("macro "));
    fs::write(&file, expanded).unwrap();
    assert_eq!(success(&file, &["interpret"]), expected.as_bytes());
}

#[test]
fn hygiene_calls_records_closures_and_format_specs() {
    compare(
        r##"macro twice(x: expr) = x + x
macro check(..x: expr):
    let tmp = x
    assert(tmp)
macro identity(name: ident, T: type):
    fn name(x: T) -> T:
        return x

identity!(ident, i32)

struct Data:
    x: i32
    y: i32 = 4

fn id[T](v: T) -> T:
    return v

fn add(x: i32, y: i32 = 5) -> i32:
    return x + y

fn total(..values: i32) -> i32:
    var n = 0
    for x in values:
        n += x
    return n

fn main():
    let tmp = 3
    check!(tmp == 3, twice!(tmp + 1) == 8)
    let x = 3
    let d = Data(x)
    let a = Data(x=1, ..d)
    print(a.x + a.y)
    let b = Some(a)
    print(b.?x ?? 0)
    let g: fn(i32) -> i32 = id
    print(g(ident(4)))
    let scale: fn(i32) -> i32 = |v|:
        let t = v + v
        t + v
    print(scale(3))
    print(total(add(y=4,x=2), add(2)))
    print(r"a\b")
    print("""a
b""")
    let v = -255
    let label = "λ"
    print(f"{v:06x} {v:b} {v:o} {255:X} {1.125:8.2f} *{label:^4}*")
"##,
        r#"5
1
4
9
13
a\b
a
b
-000ff -11111111 -377 FF     1.12 * λ  *
"#,
    );
}

#[test]
fn explicit_operators_and_mutable_index() {
    compare(
        r##"@derive(Eq, Ord)
struct Point:
    x: i32

impl Add for Point:
    type Output = Point
    fn add(self, other: Point) -> Point:
        return Point(x=self.x + other.x)

impl Neg for Point:
    fn neg(self) -> Point:
        return Point(x=-self.x)

impl AddAssign for Point:
    fn add_assign(&mut self, other: Point):
        self.x += other.x

impl Index for Point:
    type Output = i32
    fn index(&self, at: usize) -> &i32:
        assert(at == 0)
        return &self.x

impl IndexMut for Point:
    type Output = i32
    fn index_mut(&mut self, at: usize) -> &mut i32:
        assert(at == 0)
        return &mut self.x

fn main():
    var p = Point(x=1) + Point(x=2)
    let q = Point(x=8)
    assert(p < q)
    assert(p != q)
    p += q
    print(p[0])
    p[0] = 50
    print((-p).x)
"##,
        r#"11
-50
"#,
    );
}

#[test]
fn generic_destruction_including_nested_aggregate() {
    compare(
        r##"struct Tracked[T]:
    data: T
    tag: i32

impl[T] Drop for Tracked[T]:
    fn drop(&mut self):
        print(self.tag)

@derive(Copy)
struct Wrap[T]:
    value: T

fn main():
    let a = Tracked(data=String.from("tep"), tag=2)
    let b = [Tracked(data=1, tag=1)]
    let c = Wrap(value=42)
    let d = c
    print(d.value + c.value)
"##,
        r#"84
1
2
"#,
    );
}

#[test]
fn generic_interfaces_and_extension_methods() {
    compare(
        r##"trait Scale[T]:
    fn scale(&self, value: T) -> T

impl Scale[i32] for i32:
    fn scale(&self, value: i32) -> i32:
        return *self * value

trait Identity:
    fn keep[T](&self, x: T) -> T

impl Identity for i32:
    fn keep[T](&self, x: T) -> T:
        return x

fn apply[S: Scale[i32]](s: S) -> i32:
    return s.scale(7)

fn generic[I: Identity](s: I) -> bool:
    return s.keep(true)

fn main():
    print(apply(6))
    print(generic(3))
    print(1.keep(10))
"##,
        r#"42
true
10
"#,
    );
}

#[test]
fn lazy_evaluation_order_and_expected_variants() {
    compare(
        r##"macro choose(true, a: expr, b: expr) = a
macro choose(false, a: expr, b: expr) = b

enum Color:
    Blue
    Rgb(i32)

fn show(c: Color) -> i32:
    return match c:
        case Color.Blue:
            1
        case Color.Rgb(value):
            value

fn mark(n: i32) -> i32:
    print(n)
    return n

fn combine(a: i32, b: i32) -> i32:
    return a * 10 + b

fn check() -> Result[u8, i32]:
    let value: u8 = .Err(42)?
    return .Ok(value)

fn main():
    print(choose!(false, mark(6), mark(7)))
    print(combine(b=mark(3), a=mark(4)))
    let c: Color = .Blue
    print(show(c) + show(.Rgb(2)))
    let nothing: Option[i32] = None
    print(nothing.?wrapping_add(mark(5)) ?? mark(8))
    print(Some(2).?wrapping_add(mark(9)) ?? mark(10))
    print(f"{mark(1):02x}{mark(2):02x}")
    print(check().unwrap_err().to_string())
"##,
        r#"7
7
3
4
43
3
8
8
9
11
1
2
0102
42
"#,
    );
}

#[test]
fn expansion_limits_hygiene_and_invalid_fragments() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.tep");
    for (src, message) in [
        (
            "struct Endless:\n    value: Endless",
            "recursive type layout",
        ),
        (
            "struct Bad:\n    next: Box[Bad]\n    other: Bad",
            "recursive type layout",
        ),
        (
            "struct Growing[T]:\n    next: Box[Growing[T]]",
            "recursive owners",
        ),
        (
            "struct Borrowed['a]:\n    item: &'a i32\n    next: Vec[Borrowed['a]]",
            "recursive owners",
        ),
        (
            "macro leak() = local\nfn main():\n    let local = 1\n    print(leak!())",
            "__macro",
        ),
        (
            "macro call() = call!()\nfn main():\n    call!()",
            "depth limit",
        ),
        (
            "macro grow(x: expr) = grow!(x + x)\nfn main():\n    grow!(1)",
            "size limit",
        ),
        (
            "macro m(a: ident) = a\nfn main():\n    m!(1)",
            "expected ident fragment",
        ),
        (
            "macro m(a: expr) = a\nmacro m(x: expr) = x",
            "overlapping macro",
        ),
        ("macro m(1) = 2\nfn main():\n    m!(2)", "no macro pattern"),
        ("macro m() = unsafe", "unsafe"),
        ("macro m(..x: expr) = x", "repetition requires"),
        ("fn unused(x: i32 = true):\n    pass", "i32"),
        ("fn unused(x: i32 = foo()):\n    pass", "literal"),
        (
            "fn use(x: i32):\n    pass\nfn main():\n    use(x=2, 3)",
            "positional arguments",
        ),
        (
            "fn use(x: i32):\n    pass\nfn main():\n    use(1, x=2)",
            "duplicate argument",
        ),
        (
            "fn use(x: i32):\n    pass\nfn main():\n    use(y=2)",
            "unknown argument",
        ),
        (
            "fn take(..xs: String):\n    pass\nfn main():\n    let s = String.new()\n    take(s, s)",
            "move",
        ),
        ("fn main():\n    print(f\"{2:9999x}\")", "format specifier"),
        ("fn main():\n    print(f\"{true:.3}\")", "float"),
        ("fn main():\n    let color = .Red", "expected enum type"),
    ] {
        fs::write(&file, format!("{src}\n")).unwrap();
        let out = tep(&file, &["check", "--lib"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(message) && !err.contains("panicked"),
            "{src} expected {message}, got {err}"
        );
    }
}

#[test]
fn recursive_owners_have_finite_layout_and_drop_glue() {
    compare(
        r##"enum Tree:
    Leaf(i32)
    Branch(Box[Tree], Box[Tree])

fn sum(tree: &Tree) -> i32:
    return match tree:
        case Tree.Leaf(n):
            *n
        case Tree.Branch(left, right):
            sum(&**left) + sum(&**right)

struct Node:
    label: String
    children: Vec[Node]

fn main():
    let tree = Tree.Branch(Box.new(Tree.Leaf(10)), Box.new(Tree.Leaf(32)))
    print(sum(&tree))
    let child = Node(label=String.from("child"), children=[])
    let node = Node(label=String.from("root"), children=[child])
    print(node.children[0].label)
"##,
        "42\nchild\n",
    );
}
