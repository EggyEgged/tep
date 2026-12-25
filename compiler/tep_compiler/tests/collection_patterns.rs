use tep_compiler::{Config, Program, check, interpreter::interpret};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(text: &str) -> Result<Program, Vec<Diagnostic>> {
    let (module, errors) = frontend(&Source::new(0, "test", text));
    if !errors.is_empty() {
        return Err(errors);
    }
    check(module, Config::default())
}

fn run(text: &str) -> String {
    let program = compile(text).unwrap();
    let result = interpret(&program, 100_000).unwrap();
    assert_eq!(result.allocations, result.frees);
    result.stdout
}

#[test]
fn comprehensions_drop_partial_results_on_propagation() {
    let program = compile(
        r#"
struct Record:
    id: i32

impl Drop for Record:
    fn drop(&mut self):
        print(self.id)

fn accept(record: Record) -> Option[Record]:
    if record.id == 2:
        return None
    return Some(record)

fn build() -> Option[Vec[Record]]:
    let input = [Record(id=i) for i in 0..4]
    return Some([accept(item)? for item in input if item.id != 1])

fn main():
    assert(build().is_none())
"#,
    )
    .unwrap();
    let trace = interpret(&program, 100_000).unwrap();
    assert_eq!(trace.allocations, trace.frees);
    assert_eq!(trace.destructors, vec!["Record.__drop"; 4]);
    assert_eq!(trace.stdout, "1\n2\n3\n0\n");
}

#[test]
fn nested_loops_spreading_and_step_boundaries() {
    assert_eq!(
        run(r#"
fn observed(n: u8) -> u8:
    print(n)
    return n

fn main():
    let end: u8 = 255
    let xs = [i for i in (observed(250)..=observed(end)).step_by(observed(2))]
    let ys = [k for k in 254..=end]
    assert(ys.len() == 2)
    let zs = [..xs, ..ys, ..[1, 2]]
    assert(zs.len() == 7)
    assert(zs[2] == 254)
    let pairs = [(i, j) for i in 1..=3 for j in 0..i if j % 2 == 0]
    for (x, y) in pairs:
        print(x + y)
"#,),
        "250\n255\n2\n1\n2\n3\n5\n"
    );
    let p = compile("fn main():\n    for i in (0..5).step_by(0):\n        print(i)").unwrap();
    assert!(interpret(&p, 100_000).is_err());
}

#[test]
fn repetition_binding_and_tuple_assignment() {
    assert_eq!(
        run(r#"
const LENGTH: usize = 4

fn value() -> i32:
    print(7)
    return 7

fn main():
    let array = [value(); LENGTH]
    let [a, .., b] = array
    assert(a + b == 14)
    var x = String.from("x")
    var y = String.from("y")
    var n = 0
    let new_n = if n == 0:
        3
    else:
        1
    ((x, y), n) = ((y, x), new_n)
    print(&x)
    print(&y)
    print(n)
"#),
        "7\ny\nx\n3\n"
    );
}

#[test]
fn nested_sequence_coverage_and_let_guards() {
    assert_eq!(
        run(r#"
fn classify(n: i8) -> i32:
    return match n:
        case -128..0:
            -1
        case 0..=127:
            1

fn ends(data: &[i32]) -> i32:
    return match data:
        case [a, .., b] if *a < *b:
            *a + *b
        case [_, ..]:
            -1
        case []:
            0

fn main():
    assert(classify(-3) == -1)
    let word = ['q', 'r']
    match word:
        case [letter @ 'a'..='z', ..]:
            print(letter)
        case _:
            panic("not lowercase")
    let empty: [i32; 0] = []
    assert(ends(&empty) == 0)
    var stack = [1, 2, 3]
    assert(ends(&stack) == 4)
    while let Some(n) = stack.pop() if n > 1:
        print(n)
    let result = if let Some(k) = stack.pop():
        k
    else:
        10
    let label = if result < 5:
        "small"
    elif result == 10:
        "empty"
    else:
        "large"
    print(label)
"#),
        "q\n3\n2\nempty\n"
    );
}

#[test]
fn invalid_pattern_coverage_and_collection_ownership() {
    for (code, body) in [
        (
            "E0321",
            "let n: u8 = 1\n    match n:\n        case 0..10:\n            pass\n        case 4..=6:\n            pass\n        case _:\n            pass",
        ),
        (
            "E0320",
            "let n: u8 = 10\n    match n:\n        case 0..=254:\n            pass",
        ),
        (
            "E0301",
            "match 1:\n        case 5..2:\n            pass\n        case _:\n            pass",
        ),
        (
            "E0320",
            "let data = [1, 2]\n    match &data:\n        case [_, ..]:\n            pass",
        ),
        (
            "E0321",
            "let data = [1, 2]\n    match &data:\n        case [..]:\n            pass\n        case [_, _]:\n            pass",
        ),
        ("E0103", "let [.., ..] = [1; 2]"),
        ("E0301", "let [a, b] = [1; 1]"),
        (
            "E0301",
            "let data = [1, 2]\n    match &data:\n        case [a, ..] | [.., b]:\n            print(a)\n        case _:\n            pass",
        ),
        (
            "E0410",
            "var data = [1, 2]\n    match &mut data:\n        case [a, b]:\n            *a = 0\n            *b = 1\n        case _:\n            pass",
        ),
        ("E0401", "let xs = [String.from(\"owned\"); 3]"),
        (
            "E0401",
            "let s = String.from(\"single\")\n    let xs = [s for i in 0..3]",
        ),
        (
            "E0401",
            "let v = [String.from(\"x\")]\n    if let [x] = v:\n        print(x)",
        ),
        (
            "E0401",
            "let s = Some(String.from(\"x\"))\n    if let both @ Some(part) = s:\n        print(part)",
        ),
        ("E0301", "let xs = [i for i in 0..3 if 1]"),
        ("E0301", "var x = 1\n    (x, x) = (1, 2)"),
        ("E0103", "let xs = [1, i for i in 0..3]"),
        ("E0103", "let xs = {1: 2, 3}"),
    ] {
        let errors = compile(&format!("fn main():\n    {body}")).unwrap_err();
        assert_eq!(errors[0].code, code, "{body}: {errors:?}");
    }
}

#[test]
fn noncapturing_closures_retain_the_single_input_loan() {
    assert_eq!(
        run(r#"
fn apply(f: fn(&str) -> &str, text: &str) -> &str:
    return f(text)

fn main():
    let select: fn(&[i32]) -> &i32 = |xs| &xs[1]
    let values = [7, 8, 9]
    print(*select(&values))
    print(apply(|s| s.trim(), "  hello "))
"#),
        "8\nhello\n"
    );
    for body in [
        "let id: fn(&i32) -> &i32 = |x| x\n    let p = id(&42)\n    print(*p)",
        "let id: fn(&i32) -> &i32 = |x| x\n    var x = 1\n    let p = id(&x)\n    x = 2\n    print(*p)",
        "let bad: fn(&i32) -> &i32 = |x| &42",
        "let x = 1\n    let f = || &x\n    print(f())",
        "let get: fn(&[i32]) -> &i32 = |xs| &xs[0]\n    var xs = [1, 2]\n    let p = get(&xs)\n    xs.push(3)\n    print(*p)",
    ] {
        let errors = compile(&format!("fn main():\n    {body}")).unwrap_err();
        assert!(
            matches!(errors[0].code, "E0410" | "E0411"),
            "{body}: {errors:?}"
        );
    }
}

#[test]
fn block_closure_writes_through_its_exclusive_capture() {
    assert_eq!(
        run(r#"
fn main():
    var sum: i32 = 0
    var add = |x|:
        sum += x
        sum
    print(add(3))
    print(add(4))
    print(sum)
"#),
        "3\n7\n7\n"
    );
    let err = compile(
        "fn main():\n    let x = 1\n    var f = ||:\n        x = 2\n        x\n    print(f())",
    )
    .unwrap_err();
    assert_eq!(err[0].code, "E0402");
}

#[test]
fn all_returning_conditionals_and_block_closures() {
    assert_eq!(
        run(r#"
fn foo(x: i32) -> i32:
    return if x < 1:
        return 1
    else:
        return 2

fn main():
    let f: fn(&str) -> &str = |x|:
        return x
    let g = ||:
        return 42
    print(f("hi"))
    print(g())
    print(foo(3))
"#),
        "hi\n42\n2\n"
    );
}

#[test]
fn first_matching_alternative_tests_its_guard_once() {
    assert_eq!(
        run(r#"
fn deny(x: i32) -> bool:
    print(x)
    return false

fn evaluate(xs: &[i32]) -> i32:
    return match xs:
        case [a @ 0..=4, ..] | [.., a @ 2..=9] if deny(*a):
            10
        case [x, ..] | [.., x]:
            *x
        case []:
            0

fn main():
    assert(evaluate(&[3, 8]) == 3)
    assert(evaluate(&[7, 5]) == 7)
    let data = [String.from("a"), String.from("b")]
    match &data:
        case [x, .., y]:
            print(x)
            print(y)
        case _:
            panic("missing items")
    let nested = [[1, 2], [3, 4]]
    match &nested:
        case [[a, ..], .., [.., b]]:
            print(*a + *b)
        case _:
            panic("missing nested items")
"#),
        "3\n5\na\nb\n5\n"
    );
}
