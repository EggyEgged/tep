use tep_compiler::{Config, check};
use tep_frontend::{Diagnostic, Sources, parser::frontend};
fn checked(code: &str) -> Result<(), Diagnostic> {
    let mut db = Sources::default();
    db.add("ownership.tep", code);
    let (m, errors) = frontend(&db[0]);
    assert!(errors.is_empty(), "{code} {errors:?}");
    check(
        m,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .map(|_| ())
    .map_err(|e| e[0].clone())
}
fn reject(code: &str, src: &str) -> Diagnostic {
    let error = checked(src).expect_err(src);
    assert_eq!(error.code, code, "{src} {error:?}");
    error
}
const RECORD: &str = "struct Value:\n    n: i32\n";
fn function(stmts: &str) -> String {
    format!(
        "{RECORD}fn run(flag: bool):\n    {}",
        stmts.replace('\n', "\n    ")
    )
}
#[test]
fn move_joins_and_back_edges() {
    for stmts in [
        "let x = Value(n=1)\nlet y = x\nprint(x.n)",
        "let x = Value(n=1)\nif flag:\n    drop(x)\nprint(x.n)",
        "let x = Value(n=1)\nwhile flag:\n    print(x.n)\n    drop(x)",
        "let x = Value(n=1)\nwhile flag:\n    if flag:\n        drop(x)\n        continue\n    print(x.n)",
    ] {
        let e = reject("E0401", &function(stmts));
        assert!(!e.labels.is_empty());
    }
    checked(&function(
        "let x = Value(n=1)\nif flag:\n    drop(x)\n    return\nprint(x.n)",
    ))
    .unwrap();
    checked(&function(
        "var x = Value(n=1)\ndrop(x)\nx = Value(n=2)\nprint(x.n)",
    ))
    .unwrap();
}
#[test]
fn partial_moves() {
    let s = format!(
        "{RECORD}struct Pair:\n    a: Value\n    b: Value\nfn use_pair(p: Pair):\n    var q = p\n    let first = q.a\n    print(q.b.n)\n"
    );
    checked(&s).unwrap();
    reject("E0401", &format!("{s}    drop(q)"));
    checked(&format!("{s}    q.a = first\n    drop(q)")).unwrap();
}
#[test]
fn disjoint_fields_overlapping_indices() {
    checked(include_str!("../../../examples/points.tep")).unwrap();
    let e = reject(
        "E0410",
        &function(
            "var data: [i32; 2] = [0, 1]\nlet a = &mut data[0]\nlet b = &mut data[1]\n*a = 3\n*b = 2",
        ),
    );
    assert!(e.labels.len() >= 2);
    assert!(e.help.unwrap().contains("split"));
}
#[test]
fn loans_end_at_last_use() {
    checked(&function("var x = 2\nlet r = &x\nprint(*r)\nx += 1")).unwrap();
    reject(
        "E0410",
        &function("var x = 2\nlet r = &x\nx += 1\nprint(*r)"),
    );
    reject(
        "E0410",
        &function("var x = 2\nlet r = &mut x\nprint(x)\n*r += 1"),
    );
    reject(
        "E0410",
        &function("var x = 2\nlet a = &mut x\nlet b = &*a\n*a = 4\nprint(b)"),
    );
    reject("E0402", &function("let x = 2\nlet a = &mut x"));
    reject("E0402", &function("var x = 2\nlet a = &x\n*a = 4"));
}
#[test]
fn regions() {
    reject("E0411", "fn bad() -> &i32:\n    let x = 1\n    return &x");
    reject("E0411", "fn bad(a: &i32, b: &i32) -> &i32:\n    return a");
    reject(
        "E0411",
        "fn bad['a, 'b](a: &'a i32, b: &'b i32) -> &'a i32:\n    return b",
    );
    checked("fn choose['a](a: &'a i32, b: &'a i32, l: bool) -> &'a i32:\n    if l:\n        return a\n    return b").unwrap();
    reject(
        "E0411",
        "fn id(a: &i32) -> &i32:\n    return a\nfn bad() -> &i32:\n    let x = 1\n    return id(&x)",
    );
    reject(
        "E0411",
        "fn bad(a: &i32):\n    var b = a\n    if true:\n        let x = 1\n        b = &x\n    print(b)",
    );
}
#[test]
fn reborrow() {
    checked("fn add_one(a: &mut i32):\n    *a += 1\nfn add_two(a: &mut i32):\n    add_one(a)\n    add_one(a)").unwrap();
    reject(
        "E0401",
        "fn move_ref(a: &mut i32):\n    let b = a\n    *a += 1",
    );
    checked(include_str!("../../../examples/slices.tep")).unwrap();
}

#[test]
fn owned_buffers() {
    checked(include_str!("../../../examples/buffers.tep")).unwrap();
    reject(
        "E0401",
        &function("let x = String.from(\"x\")\nlet owner = x\nprint(&x)"),
    );
    reject(
        "E0401",
        &function("let v = [String.from(\"x\")]\nlet owner = v[0]"),
    );
    reject(
        "E0410",
        &function("var v = [1]\nlet first = &v[0]\nv.push(2)\nprint(first)"),
    );
    reject(
        "E0410",
        &function("var v: Vec[usize] = []\nv.push(v.len())"),
    );
    reject(
        "E0410",
        &function("var x = String.from(\"a\")\nlet v = x.as_str()\nx.push('b')\nprint(v)"),
    );
    reject(
        "E0411",
        "fn bad() -> &str:\n    let x = String.from(\"x\")\n    return &x",
    );
    reject(
        "E0411",
        "fn bad() -> &[i32]:\n    let v = [1, 2]\n    return &v[0..1]",
    );
}

#[test]
fn stored_borrows_and_destructor_liveness() {
    checked(include_str!("../../../tests/runtime/watch.tep")).unwrap();
    let watcher = "struct Watch['a]:\n    source: &'a str\nimpl Drop for Watch:\n    fn drop(&mut self):\n        print(self.source)";
    for owner in [
        "Watch(source=s.as_str())",
        "Box.new(Watch(source=s.as_str()))",
    ] {
        reject(
            "E0410",
            &format!(
                "{watcher}\nfn f():\n    var s = String.from(\"before\")\n    let x = {owner}\n    s.push('!')"
            ),
        );
    }
    let header = "struct View['a]:\n    text: &'a str\nfn f():\n    var s = String.from(\"before\")\n    let view = View(text=s.as_str())\n    let p = &view";
    reject(
        "E0410",
        &format!("{header}\n    s.push('!')\n    print(p.text)"),
    );
    reject(
        "E0410",
        &format!("{header}\n    let borrowed = p.text\n    s.push('!')\n    print(borrowed)"),
    );
    checked(&format!("{header}\n    print(p.text)\n    s.push('!')")).unwrap();
}

#[test]
fn projected_loans_and_aggregate_escape() {
    checked(include_str!("../../../examples/split.tep")).unwrap();
    checked(include_str!("../../../examples/regions.tep")).unwrap();
    reject(
        "E0411",
        "struct Views['a, 'b]:\n    first: &'a i32\n    second: &'b i32\nfn wrong['x, 'y](p: Views['x, 'y]) -> &'x i32:\n    return p.second",
    );
    reject(
        "E0411",
        "fn f() -> Option[&i32]:\n    let x = 1\n    return Some(&x)",
    );
    reject(
        "E0411",
        "fn f() -> Vec[&i32]:\n    let x = 1\n    var v = []\n    v.push(&x)\n    return v",
    );
    for src in [
        "var a = [1, 2]\nlet (l, r) = a.split_at_mut(1)\na.push(3)\nprint(r[0])",
        "var x = 0\nvar v = []\nv.push(&x)\nx = 2\nprint(v[0])",
        "var a = [1, 2]\nlet (l, r) = a.split_at_mut(1)\nlet p = &mut l[0]\nl[0] = 2\nprint(*p)",
        "var a = [1, 2]\nlet p = &a[0]\nwhile flag:\n    print(p)\n    a.push(1)",
    ] {
        reject("E0410", &function(src));
    }
    reject(
        "E0402",
        &function("let a = [1, 2]\nlet p = a.split_at_mut(0)"),
    );
    reject(
        "E0401",
        &function("let v = String.from(\"x\")\ndrop(v)\ndrop(v)"),
    );
}

#[test]
fn closure_ownership() {
    for (code, src) in [
        (
            "E0401",
            "let text=String.from(\"lost\")\nlet once=move || text\nprint(once())\nprint(once())",
        ),
        (
            "E0401",
            "let text=String.from(\"moved\")\nlet read=move || text.len()\nprint(text)",
        ),
        ("E0410", "var x=2\nlet add=|v| v+x\nx=9\nprint(add(1))"),
        (
            "E0410",
            "var text=String.new()\nvar add=|c| text.push(c)\nprint(text)\nadd('x')",
        ),
        (
            "E0402",
            "var text=String.new()\nlet add=|c| text.push(c)\nadd('x')",
        ),
        ("E0301", "let x=1\nlet f: fn(i32) -> i32 = |n| n+x"),
        ("E0411", "let x=1\nlet f=|| &x\nprint(f())"),
    ] {
        reject(code, &function(src));
    }
    reject(
        "E0501",
        "fn twice[F: Fn[i32, String]](f:F):\n    print(f(0))\nfn bad():\n    let s=String.new()\n    twice(move |x| s)",
    );
}

#[test]
fn trait_and_callback_contracts() {
    let src = include_str!("../../../examples/associated.tep");
    reject(
        "E0501",
        &src.replace("Item=u8", "Item=i32").replace(
            "source: &mut S) -> Option[u8]",
            "source: &mut S) -> Option[i32]",
        ),
    );
    reject("E0501", &src.replace("type Item = u8", "type Missing = u8"));
    reject(
        "E0501",
        &src.replace(
            "fn read(&mut self) -> Option[Self.Item]:",
            "fn read(&self) -> Option[Self.Item]:",
        ),
    );
    let generic = include_str!("../../../examples/impl.tep");
    let err = reject(
        "E0502",
        &format!(
            "{generic}\nimpl[A, B] Width for Pair[A, B]:\n    fn width(&self) -> usize:\n        return 0"
        ),
    );
    assert_eq!(err.labels.len(), 1);
    let conflict = "trait A:\n    fn get(&self) -> i32\ntrait B:\n    fn get(&self) -> i32\nstruct S:\n    n: i32\nimpl A for S:\n    fn get(&self) -> i32:\n        return 1\nimpl B for S:\n    fn get(&self) -> i32:\n        return 2\nfn f(s:S):\n    print(s.get())";
    assert_eq!(reject("E0503", conflict).labels.len(), 2);
    checked(&conflict.replace("s.get()", "A.get(&s)")).unwrap();
    reject(
        "E0504",
        "trait Bad:\n    fn take(self)\nfn f(x: &dyn Bad):\n    pass",
    );
    reject(
        "E0504",
        "trait Bad:\n    fn make(&self) -> Self\nfn f(x: &dyn Bad):\n    pass",
    );
    reject(
        "E0501",
        "trait A:\n    fn f(&self)\nstruct S:\n    n:i32\nfn g(s:S):\n    let x: &dyn A = &s",
    );
    reject(
        "E0411",
        "trait A:\n    fn f(&self)\nstruct S:\n    n:i32\nimpl A for S:\n    fn f(&self):\n        pass\nfn g() -> &dyn A:\n    let s=S(n=1)\n    return &s",
    );
    reject(
        "E0301",
        "fn f(x:i32) -> i32:\n    return x\nfn g():\n    let callback: fn(i32) -> bool = f",
    );
    reject(
        "E0303",
        "unsafe fn danger():\n    pass\nfn g():\n    let f=danger",
    );
    reject("E0303", &function("let x=42\nx()"));
}

#[test]
fn iterator_and_library_rejections() {
    for (code, src) in [
        ("E0410", "var v=[1,2]\nfor n in v.iter():\n    v.push(3)"),
        ("E0402", "let v=[1,2]\nfor n in v.iter_mut():\n    *n=1"),
        (
            "E0401",
            "let v=[1,2]\nlet n=v.into_iter().sum()\nprint(v.len())",
        ),
        ("E0301", "let v=[1].into_iter().filter(|x| *x).count()"),
        ("E0301", "let v=Some(1).filter(|x| 1)"),
        ("E0410", "var v=[1]\nlet r=&v[0]\nv.reserve(5)\nprint(r)"),
        ("E0410", "var v=[1]\nlet r=&v[0]\nv.clear()\nprint(r)"),
        ("E0410", "var x=1\nswap(&mut x,&mut x)"),
        (
            "E0410",
            "var x=Some(1)\nlet y=x.as_ref()\nlet z=x.take()\nprint(y.is_some())",
        ),
    ] {
        reject(code, &function(src));
    }
    let src = include_str!("../../../examples/iterator.tep");
    reject(
        "E0501",
        &src.replace(
            "type Item = i32\n    type Iter",
            "type Item = bool\n    type Iter",
        ),
    );
}

#[test]
fn borrowed_specialization_has_no_lifetime_extension() {
    let src = include_str!("../../../examples/borrowed_generics.tep");
    reject("E0410", &src.replace("p.swap().first", "p.swap().second"));
    reject(
        "E0411",
        "fn id[T](x:T) -> T:\n    return x\nfn bad() -> &i32:\n    let local=0\n    return id(&local)",
    );
    reject(
        "E0411",
        "fn bad() -> Vec[&str]:\n    let local=String.from(\"xy\")\n    return local.split(\"x\")",
    );
    reject(
        "E0410",
        &function(
            "var s=String.from(\"abc\")\nlet pieces=s.split(\"a\")\ns.push('d')\nprint(pieces[0])",
        ),
    );
    reject(
        "E0301",
        &function("let n=[1].into_iter().chain([true]).count()"),
    );
    reject("E0301", &function("let v=[1]\nprint(v.contains(&true))"));
}

#[test]
fn growing_instantiation_reports_user_chain() {
    let error = reject(
        "E0501",
        "fn nest[T](x:T):\n    nest([x])\nfn start():\n    nest(0)",
    );
    assert!(error.message.contains("specialization limit"));
    assert!(error.labels.iter().any(|(_, s)| s.contains("nest")));
    assert!(error.labels.iter().all(|(_, s)| !s.contains("__instance")));
}

#[test]
fn nested_region_projection_and_rejection() {
    let src = include_str!("../../../examples/nested_regions.tep");
    checked(src).unwrap();
    reject(
        "E0411",
        &src.replace("return o.pair.first", "return o.pair.second"),
    );
    reject(
        "E0410",
        &src.replace("y += 1\n    print(p.first)", "x += 1\n    print(p.first)"),
    );
    reject(
        "E0410",
        &src.replace("print(**outer)", "x += 1\n    print(**outer)"),
    );
    reject(
        "E0410",
        &function("var x=1\nlet inner=&x\nlet outer=&inner\nx=2\nprint(**outer)"),
    );
}

#[test]
fn stored_iterators_move_their_sources_and_captures() {
    for src in [
        "let xs=[1,2]\nlet e=xs.into_iter().take(1)\nprint(xs.len())",
        "let e=[1,2].into_iter().skip(1)\nlet d=e.map(|x| x+1)\nprint(e.count())",
        "let e=[1,2].into_iter().skip(1)\nprint(e.count())\nprint(e.count())",
    ] {
        reject("E0401", &function(src));
    }
    reject(
        "E0410",
        &function("var y=1\nlet e=[1].into_iter().map(|x| x+y)\ny=3\nprint(e.sum())"),
    );
    reject(
        "E0410",
        &function("var a=[1]\nvar b=[2]\nfor (x,y) in a.iter().zip(b.iter()):\n    b.push(3)"),
    );
    reject(
        "E0410",
        &function("var a=[1]\nlet r=&a[0]\na.reverse()\nprint(r)"),
    );
    reject(
        "E0301",
        &function("let e=[1].into_iter().filter_map(|x| x)"),
    );
}

#[test]
fn reordered_heads_preserve_associated_requirements() {
    let src = r#"trait Source:
    type Item
    fn read(&self) -> Self.Item

struct Byte:
    n: u8

impl Source for Byte:
    type Item = u8
    fn read(&self) -> u8:
        return self.n

struct Pair[A, B]:
    a: A
    b: B

trait HasByte:
    fn byte(&self) -> u8

impl[T: Source[Item=u8], U] HasByte for Pair[U, T]:
    fn byte(&self) -> u8:
        return self.b.read()

fn load[X: HasByte](x: X) -> u8:
    return x.byte()

fn run() -> u8:
    return load(Pair(a=10, b=Byte(n=1)))"#;
    checked(src).unwrap();
    reject(
        "E0501",
        &src.replace("a=10, b=Byte(n=1)", "a=Byte(n=1), b=10"),
    );
    reject(
        "E0501",
        &src.replace("n: u8", "n: i32")
            .replace("Item = u8", "Item = i32")
            .replace("read(&self) -> u8", "read(&self) -> i32"),
    );
}

#[test]
fn nested_lifetimes_mixed_adts_and_mutable_entries() {
    // Nested refs &'a &'b T and &'a mut &'b mut T (clamped to outer loan 'a)
    checked(
        r#"fn outer_only['a, 'b](r: &'a &'b i32) -> &'a i32:
    return *r
fn reborrow_mut['a, 'b](r: &'a mut &'b mut i32) -> &'a mut i32:
    return *r"#,
    )
    .unwrap();
    reject(
        "E0411",
        r#"fn bad_escape['a, 'b](r: &'a mut &'b mut i32) -> &'b mut i32:
    return *r"#,
    );
    reject(
        "E0411",
        r#"fn bad_inner['a, 'b](r: &'a &'b i32) -> &'b i32:
    return *r"#,
    );

    // Mixed lifetime+type ADTs: Option[&'a T], Result[&'a T, &'b U], Entry['a, K, V], Box[&'a T]
    let entry_src = r#"struct Entry['a, K, V]:
    key: K
    value: &'a mut V

impl['a, K, V] Entry['a, K, V]:
    fn into_mut(self) -> &'a mut V:
        return self.value
    fn get_mut(&mut self) -> &mut V:
        return self.value
    fn or_insert_with[F: FnOnce[V]](self, make: F) -> &'a mut V:
        let _ = make
        return self.value

fn pick_res['a, 'b](r: Result[&'a i32, &'b i32]) -> Option[&'a i32]:
    match r:
        case Ok(v):
            return Some(v)
        case Err(_):
            return None

fn read_box['a](b: Box[&'a i32]) -> &'a i32:
    return *b

fn use_entry():
    var x = 10
    let y = 20
    var e = Entry(key=1, value=&mut x)
    let r = e.or_insert_with(|| y + 1)
    *r = 30
    print(x)

fn use_box():
    var x = 5
    let b = Box.new(&x)
    let r = *b
    drop(b)
    print(*r)
    x = 6"#;
    checked(entry_src).unwrap();

    // Escaping &'a mut V through &mut self must be rejected.
    reject(
        "E0411",
        r#"struct Entry['a, K, V]:
    key: K
    value: &'a mut V
impl['a, K, V] Entry['a, K, V]:
    fn escape(&mut self) -> &'a mut V:
        return self.value"#,
    );

    // Box[&'a T] preserves inner provenance (mutating x while r is live fails E0410).
    reject(
        "E0410",
        r#"fn bad_box():
    var x = 5
    let b = Box.new(&x)
    let r = *b
    drop(b)
    x = 6
    print(*r)"#,
    );

    // Generic function taking &&i32 does not hit false overlap between [] and [DEREF_STEP].
    checked(
        r#"fn unwrap_ref[T](x: &T) -> &T:
    return x
fn use_nested():
    let a = 1
    let r = &a
    let rr = unwrap_ref(&r)
    print(**rr)"#,
    )
    .unwrap();

    // Generic function taking &mut T and Option[&mut T].
    checked(
        r#"fn id[T](x: T) -> T:
    return x
fn use_mut():
    var a = 1
    let r = id(&mut a)
    *r = 2
    let o = id(Some(&mut a))
    match o:
        case Some(p):
            *p = 3
        case None:
            pass"#,
    )
    .unwrap();

    // Borrowed associated type in Iterator (`type Item = &'a T`).
    checked(
        r#"struct RefIter['a, T]:
    item: &'a T
    done: bool

impl['a, T] Iterator for RefIter['a, T]:
    type Item = &'a T
    fn next(&mut self) -> Option[&'a T]:
        if self.done:
            return None
        self.done = true
        return Some(self.item)

fn use_ref_iter():
    let x = 99
    var it = RefIter(item=&x, done=false)
    let a = it.next()
    let b = it.next()
    print(*a.expect("one"))
    print(b.is_none())"#,
    )
    .unwrap();

    // Result with wrong lifetime in return fails E0411.
    reject(
        "E0411",
        r#"fn bad_res['a, 'b](r: Result[&'a i32, &'b i32]) -> &'a i32:
    match r:
        case Ok(v):
            return v
        case Err(e):
            return e"#,
    );

    // Box[dyn Trait] rejects borrowed values and unsized ADTs.
    reject(
        "E0411",
        r#"trait S:
    fn f(&self)
struct Borrowed['a]:
    x: &'a i32
impl['a] S for Borrowed['a]:
    fn f(&self):
        pass
fn bad():
    let n = 1
    let b: Box[dyn S] = Box.new(Borrowed(x=&n))"#,
    );
    reject(
        "E0301",
        "trait S:\n    fn f(&self)\nfn bad(v: Vec[dyn S]):\n    pass",
    );
    reject("E0301", "fn bad(b: Box[str]):\n    pass");
    reject(
        "E0504",
        "trait Bad:\n    fn view(&self) -> &str\nfn f(x: &dyn Bad):\n    pass",
    );
    // Single-lifetime ADT with mixed & and &mut fields keeps shared field immutable.
    reject(
        "E0402",
        r#"struct Mixed['a]:
    ro: &'a i32
    rw: &'a mut i32
fn bad['a](m: Mixed['a]):
    *m.ro = 1"#,
    );
}

#[test]
fn static_storage_does_not_upgrade_shared_reborrows() {
    reject(
        "E0402",
        "fn bad(r: &'static &'static mut i32):\n    **r = 1",
    );
    reject(
        "E0402",
        "fn bad(r: &'static &'static mut i32):\n    let child = &mut **r\n    *child = 1",
    );
    checked("fn valid(r: &'static mut &'static mut i32):\n    **r = 1").unwrap();
    reject(
        "E0410",
        "fn bad(r: &'static mut i32):\n    let child = &mut *r\n    *r = 1\n    *child = 2",
    );
    checked(
        "fn keep(r: &'static mut i32) -> &'static mut i32:\n    return r\nfn use_it(r: &'static mut i32):\n    let p = keep(r)\n    *p = 1",
    ).unwrap();
}

#[test]
fn reinitializing_one_local_preserves_adjacent_partial_moves() {
    let source = format!(
        "{RECORD}struct Pair:
    a: Value
    b: Value
fn exercise(flag: bool):
    var left = Pair(a=Value(n=1), b=Value(n=2))
    var middle = Pair(a=Value(n=3), b=Value(n=4))
    var right = Pair(a=Value(n=5), b=Value(n=6))
    if flag:
        drop(left.b)
        drop(middle.a)
        drop(right.a)
    middle = Pair(a=Value(n=7), b=Value(n=8))
    print(left.a.n + middle.a.n + right.b.n)
"
    );
    checked(&source).unwrap();
    for field in ["left.b", "right.a"] {
        reject("E0401", &format!("{source}    print({field}.n)"));
        checked(&format!(
            "{source}    {field} = Value(n=9)\n    print({field}.n)"
        ))
        .unwrap();
    }
}

#[test]
fn back_edge_keeps_the_later_use_as_a_witness() {
    let text = "fn update(flag: bool):
    var n = 1
    let view = &n
    while flag:
        print(*view)
        n = 2
";
    let conflict = reject("E0410", text);
    assert!(
        conflict
            .labels
            .iter()
            .any(|(span, _)| { text[span.start..span.end].contains("view") })
    );
    checked(&text.replace("n = 2", "n = 2\n        break")).unwrap();
}

#[test]
fn whole_move_witness_precedes_joined_fields() {
    let source = format!(
        "{RECORD}struct Pair:
    left: Value
    right: Value
fn selection(flag: bool):
    var p = Pair(left=Value(n=1), right=Value(n=2))
    if flag:
        drop(p.left)
    else:
        drop(p)
    print(p.left.n)
"
    );
    let expected = source.find("drop(p)").unwrap() + "drop(".len();
    let moved = reject("E0401", &source).labels[0].0;
    assert_eq!(moved.start..moved.end, expected..expected + 1);
    // Splitting the whole move leaves the other field uninitialized.
    let repaired = source.replace("    print", "    p.left = Value(n=3)\n    print");
    checked(&repaired).unwrap();
    reject("E0401", &format!("{repaired}    print(p.right.n)"));
}

#[test]
fn late_arriving_predecessor_rechecks_the_join() {
    let program = function(
        "let item = Value(n=1)\nif flag:\n    pass\nelse:\n    if item.n > 0:\n        drop(item)\nprint(item.n)",
    );
    reject("E0401", &program);
    checked(&program.replace("drop(item)", "print(item.n)")).unwrap();
}

#[test]
fn repeated_projected_uses_restore_the_next_witness() {
    let source = "struct Views['a]:
    x: &'a i32
    y: &'a i32
fn verify():
    var x = 1
    var y = 2
    let v = Views(x=&x, y=&y)
    print(*v.x)
    x += 1
    print(*v.y)
    print(*v.x)
";
    let future = source.rfind("v.x").unwrap();
    let conflict = reject("E0410", source);
    assert!(
        conflict
            .labels
            .iter()
            .any(|(span, _)| span.start <= future && span.end > future)
    );
    checked(&source[..source.rfind("    print").unwrap()]).unwrap();
}

#[test]
fn unreachable_predecessors_and_reachable_loops() {
    use tep_compiler::{
        borrowck,
        mir::{BasicBlock, Term},
    };
    let mut db = Sources::default();
    db.add(
        "orphan.tep",
        "fn main():\n    var n = 3\n    while n > 0:\n        n -= 1\n    print(n)\n",
    );
    let (m, errors) = frontend(&db[0]);
    assert!(errors.is_empty());
    let program = check(m, Config::default()).unwrap();
    let mut body = program.functions["main"].clone();
    // None of these predecessors can ever send a state. They must neither
    // stall the entry nor cause an early release before a back edge arrives.
    for to in 0..body.blocks.len() {
        body.blocks.push(BasicBlock {
            stmts: vec![],
            term: Term::Goto(to),
        });
    }
    borrowck::verify(&program.world, &body).unwrap();
    let invalid = function(
        "let x = Value(n=1)\nwhile flag:\n    if flag:\n        drop(x)\n        break\nprint(x.n)",
    );
    reject("E0401", &invalid);
}
