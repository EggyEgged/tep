# Moving existing work to tep

[Handbook](../../README.md) · [Design goals](../project/design.md) · [C interface](../systems/c-interop.md)

Treat replacement as a workload-specific decision. Start with a small component, preserve its external contract and keep the old implementation available for comparison. No source translator or ABI compatibility with native Rust is planned for the first release.

## Choose a pilot

Good early pilots include a bounded parser, fixed-size numerical transform, data conversion function or command-line report. Delay code that relies on inline assembly, an async ecosystem, a vendor-specific layout, dynamic plugins or a runtime feature that has no supported equivalent. Record the blocker in the migration report.

| Existing construct | tep design | Review point |
| --- | --- | --- |
| C pointer plus element count | `&[T]` or `&mut [T]` inside a checked adapter | Validity, aliasing, lifetime and count units |
| C sentinel or nullable result | `Option[T]` | Preserve any distinction between missing and failed |
| C integer status plus output parameter | `Result[T, Error]` internally | Keep stable status values at the boundary |
| C tagged union | Enum with payloads | Validate external discriminants before construction |
| C cleanup labels | Owners with `Drop` and fallible `finish` | Early returns clean up, panic aborts |
| C preprocessor configuration | Manifest features, target settings or a shim | Avoid changing the ABI under a feature |
| Rust owned buffer or slice | `Vec[T]` or `&[T]` | Check indexing, sizing and conversion semantics |
| Rust match expression | `match` expression with indented case values | Preserve every guard and fallback |
| Rust trait bounds | `[T: Trait]` and `impl Trait for Type` | Coherence and dynamic dispatch restrictions differ |
| Rust error propagation | `?` with explicit `map_err` when needed | No implicit conversion of error type |
| Rust closure taking ownership | `move \|x\| ...` | Check capture size and surviving borrows |
| Python list or Lua sequence | Homogeneous vector or fixed array | Zero-based indexing, one static element type |
| Python dictionary or Lua keyed table | Map, record or enum | Choose dynamic keys or a fixed schema deliberately |

## Port a binary decoder

Suppose an existing library decodes a two-byte little-endian payload length and returns a view of the payload. Preserve the distinction between a missing header and incomplete data. Extra bytes are permitted and ignored. A zero-length payload is valid.

```tep
pub enum DecodeError:
    MissingHeader
    Truncated(usize, usize)

pub fn payload(input: &[u8]) -> Result[&[u8], DecodeError]:
    if input.len() < 2:
        return Err(DecodeError.MissingHeader)

    let low = usize.from(input[0])
    let high = usize.from(input[1])
    let required = low + (high << 8)
    let available = input.len() - 2
    if required > available:
        return Err(DecodeError.Truncated(required, available))

    return Ok(&input[2..2 + required])
```

The first guard permits both index reads. Widening the input bytes before shifting avoids truncation. The second guard establishes `2 + required <= input.len()` without computing a potentially overflowing end first. No pointer cast, alignment assumption or owned output buffer is needed. The result borrows the input, so the caller must retain the original storage for as long as it uses the payload.

| Bytes | Expected outcome |
| --- | --- |
| `[]` or `[1]` | Missing header |
| `[0, 0]` | Valid empty slice |
| `[2, 0, 9, 8, 7]` | View containing 9 and 8 |
| `[3, 0, 9]` | Truncated, required 3 and available 1 |
| `[0, 1]` | Truncated, required 256 and available 0 |

At a C boundary return the offset and length through output parameters, or return a borrowed pointer with explicit validity rules. Never return an address into a temporary vector. For a Rust caller, confine the C ABI conversion to one module and express the resulting lifetime on the safe caller-facing function.

## Preserve behavior before optimizing

1. Record the old signature, ownership, accepted inputs, ordering, errors, allocation limits, target ABI and latency budget. Separate documented behavior from accidental quirks.
2. Freeze a corpus of production-shaped data with permission to use it. Add boundary inputs whose expected behavior follows the contract. Avoid treating undefined behavior in an old implementation as an oracle.
3. Build a safe tep core and a thin boundary. Keep target-specific operations in one module. Generate a header and compare it with the existing declarations.
4. Link the new component into an unchanged caller. Compare outputs, status codes, bytes consumed, resource ownership and externally visible effects.
5. Measure throughput, peak memory, allocation count, binary size and tail latency where appropriate. Investigate differences with profiles and emitted code.
6. Introduce a build-time switch to select either implementation. Roll out to a controlled workload, observe agreed metrics and preserve rollback until the new path has demonstrated parity.

## Adjust habits from higher-level languages

A Python-like indentation style does not make every value dynamically interchangeable. Use an enum for a value that can take one of several shapes. Resolve possibly missing map entries with a match. Convert text and numbers explicitly. Length is a byte count for text. Iterate scalars when that is the intended unit.

A Lua-style table used as a module becomes a file with exported definitions. A table used as an object becomes a struct and an implementation. A sequence with holes is better represented by `Vec[Option[T]]` than a sentinel element. A function needing two outputs can return a tuple. Failure belongs in `Result` so callers must decide how to handle it.

## When to keep the old component

Retain the original component when a required target, library, calling convention or semantic guarantee is missing. A small shim can be a stable long-term interface. A credible replacement claim names the workload, exact versions, unsupported cases and evidence collected under the [validation plan](../project/validation.md).
