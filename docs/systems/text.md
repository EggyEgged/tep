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
