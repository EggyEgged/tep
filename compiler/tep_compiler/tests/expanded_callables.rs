use tep_compiler::{Config, Program, check, interpreter::interpret};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let (module, errors) = frontend(&Source::new(0, "test.tep", source));
    if !errors.is_empty() {
        return Err(errors);
    }
    check(module, Config::default())
}

fn output(source: &str) -> String {
    let p = compile(source).unwrap();
    interpret(&p, 100_000).unwrap().stdout
}

#[test]
fn indirect_shared_results_preserve_all_possible_loans() {
    assert_eq!(
        output(
            r#"
fn get(i: usize, data: &[i32]) -> &i32:
    return &data[i]

fn main():
    let pick: fn(bool, &i32, &i32) -> &i32 = |left, a, b|:
        if left:
            return a
        return b
    let field: fn(usize, &[i32]) -> &i32 = get
    let data: [i32; 3] = [11, 22, 33]
    let x = field(1, &data)
    let y = field(2, &data)
    print(*pick(true, x, y))
    print(*pick(false, x, y))
"#
        ),
        "22\n33\n"
    );
    for mutated in ["a", "b"] {
        let errors = compile(&format!(
            r#"
fn main():
    var a = 1
    var b = 2
    let pick: fn(&i32, &i32) -> &i32 = |x, y| x
    let value = pick(&a, &b)
    {mutated} = 10
    print(*value)
"#
        ))
        .unwrap_err();
        assert_eq!(errors[0].code, "E0410", "{errors:?}");
    }
}

#[test]
fn borrowed_callable_cannot_leak_temporary_capture_or_exclusive_input() {
    for example in [
        "let f: fn(i32, &i32) -> &i32 = |x, y| &x",
        "let f: fn(&i32, &i32) -> &i32 = |x, y| &42",
        "let f: fn(&i32, &mut i32) -> &i32 = |x, y| x",
        "let f: fn(&i32, &&i32) -> &i32 = |x, y| x",
        "let n = 42\n    let f = |x| &n\n    print(*f(&n))",
        "let f: fn(&i32, &i32) -> &i32 = |x, y| y\n    let n = 3\n    let got = f(&n, &4)\n    print(*got)",
    ] {
        let errors = compile(&format!("fn main():\n    {example}")).unwrap_err();
        assert!(
            matches!(errors[0].code, "E0411" | "E0410" | "E0900"),
            "{example}: {errors:?}"
        );
    }
}

#[test]
fn const_impls_specialize_receivers_and_projections() {
    assert_eq!(
        output(
            r#"
struct Buffer[T, const N: usize]:
    values: [T; N]

impl[T, const N: usize] Buffer[T, N]:
    fn width(&self) -> usize:
        return N

trait Measure:
    type Row
    fn count(&self) -> usize

impl[T, const N: usize] Measure for Buffer[T, N]:
    type Row = [T; N]
    fn count(&self) -> usize:
        return N

fn report[T: Measure[Row=[i32; 3]]](value: &T):
    print(value.count())

fn main():
    let xs: Buffer[i32, 3] = Buffer(values=[1, 2, 3])
    let ys: Buffer[i32, 2] = Buffer(values=[4, 5])
    print(xs.width())
    print(ys.width())
    report(&xs)
    print(ys.count())
"#
        ),
        "3\n2\n3\n2\n"
    );
}

#[test]
fn const_impls_match_nested_array_lengths_and_reject_overlap() {
    let base = r#"
struct View[T]:
    data: T

impl[const N: usize] View[[u8; N]]:
    fn length(&self) -> usize:
        return N

fn main():
    let bytes: [u8; 2] = [42, 77]
    let v = View(data=bytes)
    print(v.length())
"#;
    assert_eq!(output(base), "2\n");
    for target in ["View[[u8; 2]]", "View[[u8; 0]]"] {
        let errors = compile(&format!(
            "{base}\nimpl {target}:\n    fn length(&self) -> usize:\n        return 0"
        ))
        .unwrap_err();
        assert_eq!(errors[0].code, "E0502", "{errors:?}");
    }
    let errors = compile(&base.replace("View[[u8; N]]", "View[[u8; 2]]")).unwrap_err();
    assert_eq!(errors[0].code, "E0501", "{errors:?}");
}

#[test]
fn trait_method_contracts_preserve_bounds_through_generic_callers() {
    let base = r#"
trait Duplicate:
    fn copy_pair[T: Copy + Display](&self, value: T) -> (T, T)

struct Printer:
    id: i32

impl Duplicate for Printer:
    fn copy_pair[T: Display + Copy](&self, value: T) -> (T, T):
        print(value)
        return (value, value)

fn apply[D: Duplicate](d: &D):
    let (left, right) = d.copy_pair(21)
    print(left + right)

fn main():
    let printer = Printer(id=7)
    apply(&printer)
"#;
    assert_eq!(output(base), "21\n42\n");
    for bad in ["Display", "Copy + Send + Display"] {
        let errors = compile(&base.replace("Display + Copy", bad)).unwrap_err();
        assert!(
            errors[0].message.contains("bounds do not match"),
            "{errors:?}"
        );
    }
    let bad = base
        .replace("d.copy_pair(21)", "d.copy_pair(String.from(\"borrow\"))")
        .replace("print(left + right)", "print(left)");
    let errors = compile(&bad).unwrap_err();
    assert!(errors[0].message.contains("Copy"), "{errors:?}");
}

#[test]
fn repeated_length_constraints_and_const_destructors() {
    let base = r#"
struct Grid[const M: usize, const N: usize]:
    values: [[i32; N]; M]

trait Shape:
    fn width(&self) -> usize

impl[const N: usize] Shape for Grid[N, N]:
    fn width(&self) -> usize:
        return N

impl Shape for Grid[1, 2]:
    fn width(&self) -> usize:
        return 2

impl[const M: usize, const N: usize] Drop for Grid[M, N]:
    fn drop(&mut self):
        print(M)
        print(N)

fn main():
    let square: Grid[1, 1] = Grid(values=[[1]])
    let row: Grid[1, 2] = Grid(values=[[2, 3]])
    print(square.width())
    print(row.width())
"#;
    assert_eq!(output(base), "1\n2\n1\n2\n1\n1\n");
    let errors = compile(&base.replace("impl Shape for Grid[1, 2]", "impl Shape for Grid[2, 2]"))
        .unwrap_err();
    assert_eq!(errors[0].code, "E0502", "{errors:?}");
}
