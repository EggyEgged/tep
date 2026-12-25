use tep_compiler::{Config, Layer, Program, check, interpreter::interpret, target::TARGETS};
use tep_frontend::{Diagnostic, Source, parser::frontend};

fn compile(source: &str, config: Config) -> Result<Program, Diagnostic> {
    let (module, errors) = frontend(&Source::new(0, "meta.tep", source));
    assert!(errors.is_empty(), "{errors:?}");
    check(module, config).map_err(|mut errors| errors.remove(0))
}

fn run(source: &str, expected: &str) {
    let program = compile(source, Config::default()).unwrap();
    assert_eq!(interpret(&program, 100000).unwrap().stdout, expected);
}

fn reject(source: &str, message: &str) {
    let error = compile(
        source,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap_err();
    assert!(error.message.contains(message), "{source}: {error:?}");
}

#[test]
fn examples() {
    run(
        include_str!("../../../examples/metaprogramming/lookup.tep"),
        "Trace\n5\nInfo\n4\nWarning\n7\nError\n5\n",
    );
    run(
        include_str!("../../../examples/metaprogramming/buffer.tep"),
        "4\n2\n10\n17\n[i32; 4]\n",
    );
    run(
        include_str!("../../../examples/metaprogramming/units.tep"),
        "length in cm\n25\n100\n",
    );
}

#[test]
fn reflection_uses_checked_declarations() {
    run(
        r#"
import core.reflect
import core.comptime

@repr(C)
struct Sample:
    a: u8
    b: u32

impl Sample:
    fn score(&self) -> u32:
        return self.b

trait Cost:
    fn cost(&self) -> usize

impl Cost for Sample:
    fn cost(&self) -> usize:
        return 9

enum Event:
    Empty
    Log(i32, Sample)

type Choice = Option[Sample]
fn read(flag: bool, bytes: &[u8]) -> u16:
    return 4

const_assert(reflect.fields(Sample)[0] == "a")
const_assert(reflect.field_types(Sample)[1] == "u32")
const_assert(reflect.arguments(Choice)[0] == "Sample")
const_assert(reflect.payload_types(Event, Log)[1] == "Sample")
const_assert(reflect.category(Event) == "enum")
const_assert(reflect.implements(Sample, Cost))
const_assert(reflect.result(read) == "u16")
const_assert(reflect.parameters(read)[1] == "&[u8]")
const_assert(reflect.methods(Sample)[1] == "score(&Sample) -> u32")
const_assert(reflect.attributes(Sample)[0] == "repr(C)")
const_assert(reflect.name(Choice) == "Option[Sample]")
const_assert(reflect.offset_of(Sample, b) == 4)

fn main():
    for sig in reflect.methods(Sample):
        print(sig)
    for contract in reflect.traits(Sample):
        print(contract)
"#,
        "Cost.cost(&Sample) -> usize\nscore(&Sample) -> u32\nCost\nSend\nSync\n",
    );
}

#[test]
fn lengths_are_inferred_from_inputs_and_results() {
    run(
        r#"
type Row[T, const N: usize] = [T; N]
struct Grid[T, const N: usize]:
    rows: [Row[T, N]; N]

fn fill[const N: usize](x: u8) -> [u8; N]:
    return [x; N]

fn sum[const N: usize](a: [u8; N], b: [u8; N]) -> u8:
    var total: u8 = 0
    for i in 0..N:
        total += a[i] + b[i]
    return total

fn main():
    let bytes: [u8; 3] = fill(7)
    print(sum(bytes, [2, 3, 4]))
    let board: Grid[i32, 2] = Grid(rows=[[1, 2], [3, 4]])
    print(board.rows[1][1])
"#,
        "30\n4\n",
    );
    reject(
        "fn f[const N: usize](a: [i32; N], b: [i32; N]):\n    pass\nfn g():\n    f([1, 2], [3])",
        "expected",
    );
    reject("struct Bad[const N: usize]:\n    x: N", "expected a type");
    reject(
        "struct A[const N: usize]:\n    x: [i32; N]\ntype Bad = A[16777217]",
        "array length",
    );
    reject(
        "struct A[const N: usize]:\n    x: [i32; N]\ntype Bad = A[bool]",
        "constant",
    );
    reject(
        "fn f[const N: usize]() -> usize:\n    return N\nfn g():\n    print(f())",
        "infer",
    );
}

#[test]
fn const_text_and_array_processing_matches_runtime() {
    run(
        r#"
import core.reflect
import core.comptime

const fn spaces(s: &str) -> usize:
    var n: usize = 0
    for c in s.chars():
        if c == ' ':
            n += 1
    return n

const VALUE: &str = comptime.concat("café", " λ x")
const COUNT: usize = spaces(VALUE)
const_assert(COUNT == 2)

fn main():
    print(COUNT)
    print(spaces(VALUE))
"#,
        "2\n2\n",
    );
    run(
        r#"
import core.comptime
const WORD: &str = comptime.upper("  λabc  ")
const_assert(WORD.trim().starts_with("λA"))
const_assert(WORD.trim_end().contains("ABC"))
const_assert(WORD.trim_start().ends_with("BC  "))
const_assert(WORD.char_count() == 8 and WORD.len() == 9)

const fn count() -> usize:
    let numbers: [u8; 4] = [7; 4]
    var n: usize = 0
    for number in numbers:
        if number == 7:
            n += 1
    let a: u8 = 254
    for i in a..=u8.MAX:
        n += 1
    return n

const COUNT: usize = count()

fn main():
    print(COUNT)
    print(count())
"#,
        "6\n6\n",
    );
}

#[test]
fn bounds_and_effects_cover_all_paths() {
    reject(
        "const BIG: [u8; 16777216] = [1; 16777216]",
        "limit exceeded",
    );
    reject(
        "const BIG: [[u8; 4096]; 4096] = [[1; 4096]; 4096]",
        "limit exceeded",
    );
    reject(
        "import core.comptime\nfn f(s: &str):\n    print(comptime.upper(s))",
        "local binding",
    );
    reject(
        "import core.reflect\nconst X: &str = reflect.name(7)",
        "declaration name",
    );
    reject(
        "import core.reflect\nconst X: &str = reflect.whatever(u8)",
        "unknown core.reflect",
    );
    reject(
        "import core.reflect\nenum E:\n    X\nconst_assert(reflect.payload_types(E, Bad).is_empty())",
        "unknown variant",
    );
    reject(
        "const fn f(s: &str) -> bool:\n    if s.starts_with(\"x\"):\n        print(s)\n    return true",
        "not allowed",
    );
}

#[test]
fn core_queries_use_target_layout() {
    let source = r#"
import core.reflect
struct Address[const N: usize]:
    words: [usize; N]

type Pair = Address[2]
const_assert(reflect.size_of(Pair) == 2 * size_of(usize))
const_assert(reflect.align_of(Pair) == align_of(usize))
const_assert(reflect.size_of(Pair) == 8 or cfg("target_pointer_width=64"))
const_assert(reflect.size_of(Pair) == 16 or cfg("target_pointer_width=32"))
"#;
    for &target in TARGETS.iter() {
        let config = Config {
            executable: false,
            layer: Layer::Core,
            ..Config::default()
        }
        .with_target(target);
        compile(source, config).unwrap();
    }
}

#[test]
fn constant_functions_specialize_lengths() {
    run(
        r#"
const fn fill[const N: usize](n: u32) -> [u32; N]:
    return [n; N]

const fn total[const N: usize](values: [u32; N]) -> u32:
    var result: u32 = 0
    for i in 0..N:
        result += values[i]
    return result

const VALUES: [u32; 3] = fill(5)
const_assert(total(VALUES) == 15, "three copies of five")
const_assert(total([1, 2]) == 3)

fn main():
    print(total(VALUES))
    print(total([9, 7]))
"#,
        "15\n16\n",
    );
    reject(
        "const_assert(false, \"layout mismatch\")",
        "layout mismatch",
    );
}

#[test]
fn private_fields_and_methods_stay_hidden() {
    let (mut exports, errors) = frontend(&Source::new(
        1,
        "export.tep",
        r#"
pub struct Token:
    secret: u8
    pub size: u16

impl Token:
    fn private_method(&self):
        pass
    pub fn visible(&self):
        pass
"#,
    ));
    assert!(errors.is_empty());
    let (client, errors) = frontend(&Source::new(
        2,
        "client.tep",
        r#"
import core.reflect as meta
const_assert(meta.fields(Token).len() == 1)
const_assert(meta.fields(Token)[0] == "size")
const_assert(meta.field_types(Token)[0] == "u16")
const_assert(meta.methods(Token).len() == 1)
const_assert(meta.methods(Token)[0] == "visible(&Token) -> ()")
"#,
    ));
    assert!(errors.is_empty());
    exports.items.extend(client.items);
    check(
        exports,
        Config {
            executable: false,
            ..Config::default()
        },
    )
    .unwrap();
}

#[test]
fn inherent_constants_are_visible_at_layout_time() {
    run(
        r#"
struct Packet:
    data: [u8; Packet.SIZE]

impl Packet:
    pub const SIZE: usize = Packet.WORDS * 2
    const WORDS: usize = 2
    fn size(&self) -> usize:
        return Self.SIZE

const_assert(Packet.SIZE == 4)
const_assert(size_of(Packet) == 4)

fn main():
    let packet = Packet(data=[1, 2, 3, 4])
    print(packet.size())
    print(Packet.SIZE)
"#,
        "4\n4\n",
    );
    reject(
        "struct A:\n    x: i32\nimpl A:\n    const X: i32 = A.X",
        "cyclic",
    );
    reject(
        "struct A:\n    x: i32\nimpl A:\n    const foo: i32 = 1\n    fn foo():\n        pass",
        "already declared",
    );
    reject(
        "enum A:\n    X\nimpl A:\n    const X: i32 = 1",
        "already declared",
    );
    let (mut library, errors) = frontend(&Source::new(
        1,
        "library.tep",
        "pub struct A:\n    pub x: u8\nimpl A:\n    const SECRET: usize = 2",
    ));
    assert!(errors.is_empty());
    let (client, errors) = frontend(&Source::new(
        2,
        "client.tep",
        "fn main():\n    print(A.SECRET)",
    ));
    assert!(errors.is_empty());
    library.items.extend(client.items);
    let errors = check(library, Config::default()).unwrap_err();
    assert_eq!(errors[0].code, "E0210");
}

#[test]
fn alias_constraints_are_checked_on_expansion() {
    run(
        r#"
type Row[T: Copy, const N: usize] = [T; N]
type Pair[U: Copy] = Row[U, 2]
fn first[T: Copy](xs: Pair[T]) -> T:
    return xs[0]
fn main():
    let numbers: Pair[i32] = [7, 9]
    print(first(numbers))
"#,
        "7\n",
    );
    reject(
        "type Pair[T: Copy] = (T, T)\ntype Bad = Pair[String]",
        "does not satisfy 'Copy'",
    );
    reject(
        "type Pair[T: Copy] = (T, T)\ntype Bad[U] = Pair[U]",
        "does not satisfy 'Copy'",
    );
    reject(
        "type Handle[T: Send] = T\ntype Bad = Handle[*const i32]",
        "does not satisfy 'Send'",
    );
    reject("type Bad[T: Unknown] = T", "aliases support");
}
