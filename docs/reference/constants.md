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
- Call a non-generic module-level `const fn` with positional arguments. The ordinary type and ownership checker also checks its body. A separate operation check rejects effects such as I/O and calls to ordinary functions even on paths never taken during evaluation. Heap owners, destructors, raw access, unions and bitfield construction are outside this subset.
- Use `size_of(Type)`, `align_of(Type)` or `offset_of(Type, field)` with a named type or alias. Each returns `usize`. A length may depend on a later declaration's layout. Cyclic dependencies fail. A top-level `const_assert(condition)` requires the boolean expression to evaluate to true.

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

These layout assertions describe the current x86-64 targets. A memory layout can include padding. Encode each field explicitly when defining a file format.

## Constant parameters

A type alias may mix types with `const N: usize` parameters. Pass an integer literal or named `usize` constant in the corresponding position. Use the parameter in an array length or forward it to another alias. Alias expansion checks each concrete length against the array limit of 16,777,216 elements. Arbitrary expressions in the brackets, length inference on functions, and constant parameters on nominal records and traits remain unsupported.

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

Run this file with `tep run example.tep` for 4 or `tep run example.tep --cfg wide` for 8. Repeat `--cfg` for more flags. Flags are exact strings consisting of ASCII letters, digits, underscores, dots, hyphens and equals signs. The compiler reserves the `target_` prefix. The current target keys are `target_arch=x86_64`, `target_pointer_width=64`, `target_endian=little` and either `target_os=linux` or `target_os=none` for a freestanding specification. Absent flags evaluate to false.

Use `@cfg` or `@cfg_not` on module declarations, including imports. The frontend parses both choices. The loader filters inactive declarations before opening imported files or checking for duplicate names. A regular `if cfg("wide")` still requires both branches to type check. The incremental build fingerprint includes the flag list. Editor snapshots use the default hosted configuration.

## Limits and failures

Evaluation uses target-width checked arithmetic. Division by zero for integers, overflow, invalid shifts, an invalid array index and a failed assertion are diagnostics. Calls cannot recursively re-enter an active function. Function calls and named constants share the type expansion stack, bounded at 48 entries. Expression and block nesting has a separate limit of 64. An evaluation has 65,536 units for expressions, statements and copies of local values. A separate type-level length query begins its own evaluation and keeps the same expansion stack. The budget is a guard against runaway work. It is not a fixed source-level loop count.
