# Text and numbers

These experimental methods operate on UTF-8 `&str` and String views. See
[words.tep](../../examples/words.tep) for executable examples, including
multibyte characters, signed minimum, overflow and malformed floats.
Offsets and lengths are bytes. `char_count() -> usize` counts Unicode scalar
values in linear time. It does not count grapheme clusters.

The following core methods inspect borrowed data. Results that contain views
borrow the receiver. A delimiter can be dropped independently.

- `find(needle: &str)` and `rfind(needle: &str)` return `Option[usize]`.
  Empty needles match the beginning and end respectively. Straightforward
  substring searches can take O(text length × needle length).
- `strip_prefix(prefix: &str)` and `strip_suffix(suffix: &str)` return
  `Option[&str]`. `split_once(delimiter: &str)` returns
  `Option[(&str, &str)]`. A missing match returns None.
- `trim_start()` and `trim_end()` return views without ASCII whitespace
  at the requested end.
- `parse_bool() -> Option[bool]` accepts true and false. Integer parsing
  uses `Result[T, ParseIntError]` for parse_u32, parse_u64, parse_i64 and
  `parse_radix(base: u64)` returning u64. Invalid digits and overflow fail.
  Parsing takes linear time.

In the allocation layer `split_whitespace() -> Vec[&str]` skips runs of
ASCII whitespace. `repeat(count: usize)`, `replace_once(old: &str, new: &str)`,
`to_ascii_uppercase()` and `to_ascii_lowercase()` return fresh strings.
Non-ASCII scalars are preserved. Output storage scales with the result.
Infallible allocation and arithmetic can panic.

Hosted `parse_f64() -> Option[f64]` accepts finite decimal forms with
optional sign, fraction and exponent. It rejects whitespace and trailing
characters. Native conversion copies input to a terminated buffer and uses
a per-call C numeric locale. Temporary allocation failure also yields None.
The interpreter uses Rust's f64 parser. Underflow can round to zero.

## Reusing an owned buffer

`String.with_capacity(n)` creates an empty buffer with room for at least
`n` bytes. `clear()` keeps the allocation. `pop()` removes one Unicode scalar
and returns `None` for an empty string. `truncate(n)` shortens the string to
`n` bytes and leaves it unchanged if it is already short enough. Cutting
through a multibyte character panics. The [string buffer example](../../examples/string_ops.tep)
pops four scalars encoded in ten bytes.

An interpolated expression can call a function, invoke a method or perform
arithmetic. See [expression interpolation](../../examples/format_expr.tep)
for a complete program.

## Raw text, multiple lines and interpolation

```tep
fn main():
    let path = r"logs\today"
    let readings = [10, 20]
    let mean = 15.0
    print(f"""{path}
sum {readings[0] + readings[1]:04X}
mean {mean:8.2f}""")
```

The raw prefix preserves backslashes. Triple double quotes permit physical
newlines and preserve indentation within the literal. A triple-quoted
literal can take the raw prefix or the interpolation prefix. Use `{{` and
`}}` for literal braces in interpolated text. A field contains an expression
and an optional format specification after a top-level colon. Calls, grouped
arithmetic, member selection and indexing use ordinary evaluation rules.
Fields are evaluated exactly once in source order and appended to one
owned String. A user `Display` method can allocate an additional String.

| Specifier | Meaning |
| --- | --- |
| `<8`, `>8`, `^8` | Left, right or center in a minimum width of eight Unicode scalars |
| `06x` | Lowercase hexadecimal with sign-aware zero padding |
| `b`, `o`, `x`, `X` | Binary, octal, lowercase or uppercase hexadecimal magnitude, with a minus sign for negatives |
| `.3`, `.3f` | Three digits after the decimal point for a float |

Width is at most 4096. Precision ranges from zero through 18. Width counts
scalars, independently of screen column width. It never truncates. Integer
bases and float precision require the corresponding operand type. Scalar
numbers, booleans and characters also offer `.to_string()` with default
formatting. These operations need allocation and the target's formatting
support. In particular the freestanding Wasm formatter lacks float output.
