# Constant evaluation and configuration

[Handbook](../../README.md) · [Types](types.md) · [Layout](../systems/memory.md)

A constant declaration names a value that the compiler must compute before code generation. A `const fn` has an ordinary checked body and can also run at compile time. An ordinary call in a run-time expression has the usual semantics and carries no guarantee of folding.

```tep
type Row[T, const N: usize] = [T; N]

const fn squares() -> Row[i32, 4]:
    var values: Row[i32, 4] = [0, 0, 0, 0]
    var next: i32 = 1
    for i in 0..values.len():
        values[i] = next * next
        next += 1
    return values

const TABLE: Row[i32, 4] = squares()

const_assert(TABLE[3] == 16)

fn main():
    print(TABLE[2])
```

Try `tep run examples/systems/lookup.tep`. The example generates a table of population counts and compares all entries to an ordinary call at run time.

## What can be evaluated

- Use primitive literals, names, integer limits, unary and binary operators, fixed arrays, tuples and plain records. Use named fields to construct a record. Normal field visibility applies.
- Index fixed arrays with `usize`, read their length and select record fields. Assign to initialized local variables, including array elements and plain fields. Declare the type on an array initializer and on numeric locals when the desired width differs from the default. The evaluator uses local expression context and defaults an unconstrained integer to `i32`. Inference from later uses alone can fail here.
- Use simple `let` and `var` bindings, `if`, `elif`, `else`, `while`, integer half-open range loops, `continue`, `break`, `return` and `assert`. Both sides of a logical expression are checked. Short-circuiting skips evaluation of the unused operand.
- Call a module-level `const fn` with positional arguments. The ordinary type and ownership checker also checks its body. A separate operation check rejects effects such as I/O and calls to ordinary functions even on paths never taken during evaluation. Heap owners, destructors, raw access, unions and bitfield construction are outside this subset.
- Use `size_of(Type)`, `align_of(Type)` or `offset_of(Type, field)` with a named type or alias. Each returns `usize`. A length may depend on a later declaration's layout. Cyclic dependencies fail. A top-level `const_assert(condition)` requires the boolean expression to evaluate to true. An optional second argument supplies a literal diagnostic message.

```tep
@repr(C)
struct Header:
    kind: u8
    count: u32

const WIDTH: usize = size_of(Header)

type HeaderBytes = [u8; WIDTH]

const_assert(align_of(Header) == 4)
const_assert(offset_of(Header, count) == 4)
```

These layout assertions hold for the targets in the [platform matrix](../project/platforms.md). A memory layout can include padding. Encode each field explicitly when defining a file format.

## Constant parameters

A record, enum, alias, impl or module function may declare `const N: usize`.
Types can mix type and length arguments. In a type position supply an integer
literal or named `usize` constant. In calls the lengths are inferred through
fixed-array arguments, nominal type arguments and expected results. Conflicting
or unresolved lengths are errors. Specializations with different lengths have
distinct identities. Inside the body `N` is an immutable `usize` value.

```tep
struct Buffer[T, const N: usize]:
    data: [T; N]

const fn fill[const N: usize](byte: u8) -> [u8; N]:
    return [byte; N]

const HEADER: [u8; 4] = fill(7)
const_assert(HEADER[3] == 7, "header initialization failed")

impl[T, const N: usize] Buffer[T, N]:
    fn capacity(&self) -> usize:
        return N

fn main():
    let packet: Buffer[u8, 4] = Buffer(data=HEADER)
    print(packet.capacity())
```

An impl's constant parameters must occur in its receiver type. The compiler
infers them through nominal arguments and fixed arrays. In
`impl[const N: usize] Shape for Grid[N, N]` the two lengths must match.
A second impl for `Grid[1, 2]` is disjoint. An impl for `Grid[2, 2]`
overlaps and produces E0502. Generic destructors must cover every length.

Try [fixed buffers](../../examples/metaprogramming/buffer.tep). A repeated
initializer evaluates the element once. More than one element requires
`Copy`. Runtime repetition is limited to 65,536 elements and constant
initialization also consumes the evaluation budget. Concrete array lengths
and constant arguments range from 0 through 16,777,216. Arbitrary length
arithmetic in brackets, constant parameters on trait declarations, and type
parameters on `const fn` remain unsupported. Annotate nested array literals
or intermediate values when local inference lacks enough information.

An alias may require `Copy`, `Send` or `Sync`, including combinations
such as `type Pair[T: Copy + Send] = (T, T)`. Each use must establish the
bounds, including forwarding from a generic function. Alias bounds on
user-defined traits are rejected. During early record layout, Send/Sync
obligations are unavailable and a user-defined Copy impl can be unresolved.
Prefer unconstrained aliases for such fields.

## Associated constants

A non-generic record or enum can declare constants in an inherent impl
in its defining module. Refer to the constant by its type, including in a
field's array length. Inside methods, `Self.SIZE` also denotes the value.
Ordinary module privacy applies. A constant cannot duplicate an inherent
method or enum variant.

```tep
struct Packet:
    data: [u8; Packet.SIZE]

impl Packet:
    pub const SIZE: usize = 4

const_assert(size_of(Packet) == Packet.SIZE)
```

## Text and iteration

A constant function can iterate over fixed arrays with copyable elements,
text scalars from `.chars()`, half-open and inclusive integer ranges, and
[reflected field and variant names](reflection.md). The ordinary checker
also checks its runtime body. The evaluator implements byte length, emptiness,
`char_count`, `contains`, `starts_with`, `ends_with`, `trim`, `trim_start`
and `trim_end` on UTF-8 text. Trimming removes spaces and ASCII codes 9–13.
Runtime and compile-time indexing use the same checked array bounds.

Import `core.comptime` for `comptime.concat(a, b, ...)`,
`comptime.upper(text)` and `comptime.lower(text)`. These compiler operations
take text literals or module constants, including associated constants.
They produce immutable `&str` values with static storage. ASCII case changes
preserve non-ASCII characters. To compose transformations, give intermediate
results constant names. See [units](../../examples/metaprogramming/units.tep).

## Configuration

```tep
@cfg("wide")
type Word = u64

@cfg_not("wide")
type Word = u32

const_assert(cfg("target_endian=little"))

fn main():
    print(size_of(Word))
```

Run this file with `tep run example.tep` for 4 or `tep run example.tep --cfg wide` for 8.
Repeat `--cfg` for more flags. Flags are exact strings consisting of ASCII letters,
digits, underscores, dots, hyphens and equals signs. The compiler reserves the
`target_` prefix. Absent flags evaluate to false.

### Target facts

The [selected compilation target](../tools/cross-compilation.md) determines
the built-in flags, including when the compiler runs on a different CPU.
Use `tep target info wasm32-wasip1` to inspect a description.

| Key | Values and meaning |
| --- | --- |
| `target_triple` | Canonical name from `tep target list`, such as `aarch64-unknown-linux-gnu` |
| `target_arch` | `x86_64`, `x86` (i686), `arm` (including Thumb), `aarch64`, `riscv64` or `wasm32` |
| `target_os` | `linux`, `windows`, `macos`, `wasi`, `unknown` (browser module) or `none` (freestanding) |
| `target_family` | `unix` (Linux or macOS), `windows` or `wasm`. Absent on freestanding targets |
| `target_env`, `target_abi` | Environment and calling convention from the description, e.g. `gnu` and `aapcs64` on AArch64 Linux |
| `target_pointer_width`, `target_endian` | `32` or `64` bits and `little` for all current targets |
| `target_feature` | Baseline CPU features plus those selected by `--target-cpu`, e.g. `neon`, `simd128` or `v` |
| `target_has_atomic` | Supported atomic widths among `8`, `16`, `32`, `64`, and `ptr` for pointer width. Thread APIs also require runtime support |

Use `@cfg` or `@cfg_not` on module declarations, including imports. The
frontend parses both choices. The loader filters inactive declarations
before opening imported files or checking for duplicate names. A regular
`if cfg("wide")` still requires both branches to type check. Use declaration
attributes to exclude a host operation unavailable on the selected target.

```tep
@cfg("target_pointer_width=32")
const WIDTH: usize = 4

@cfg_not("target_pointer_width=32")
const WIDTH: usize = 8

const_assert(size_of(usize) == WIDTH)
```

The build fingerprint includes the selected target, CPU and flag list.
Project editor snapshots read the target and flags from project settings.

## Limits and failures

Evaluation uses target-width checked arithmetic. Division by zero for integers, overflow, invalid shifts, an invalid array index and a failed assertion are diagnostics. Calls cannot recursively re-enter an active function. Function calls and named constants share the type expansion stack, bounded at 48 entries. Expression and block nesting has a separate limit of 64. An evaluation has 65,536 units shared by expressions, statements, aggregate elements, repeated values, reflected results and text bytes. The evaluator charges repeated values before allocating storage. It has no filesystem, network or process APIs. A separate type-level length query begins its own evaluation and keeps the same expansion stack. The budget is a guard against runaway work. It is not a fixed source-level loop count.
