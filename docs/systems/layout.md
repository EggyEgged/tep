# Target data layout and explicit records

[Memory](memory.md) · [C interoperability](c-interop.md) · [Data declarations](../reference/data.md)

Run `tep run examples/systems/layout.tep` or `tep interpret examples/systems/layout.tep`.
The [compilation target](../tools/cross-compilation.md) determines the data model and C ABI.
Use `@repr(C)` on each record that crosses the C boundary. Pass records by
pointer. A C ABI for aggregate parameters and results by value is still open.

## Data model

A word is four bytes on i686, 32-bit ARM (including Thumb) and wasm32.
It is eight bytes on x86-64, AArch64 and RV64. All targets in the
[platform matrix](../project/platforms.md) use little-endian storage.
Each object, including padding, must fit a signed word in bytes. This
bounds layout independently of the available stack, heap or linear memory.

| Type | Storage in this compiler |
| --- | --- |
| `usize`, `isize`, thin pointer or reference, function pointer | One word |
| Slice reference, `&str` | Address and length, two words |
| Borrowed or boxed trait object | Data and vtable pointers, two words |
| `String`, `Vec[T]` | Pointer, length and capacity, three words |
| Closure | Aggregate of captures in the compiler's chosen order |
| Ordinary enum | Tag followed by separately aligned payload slots |
| Integer-represented fieldless enum | The chosen integer type |

These are private representations. Pass a typed pointer and a separate
length to C. Use [configuration flags](../reference/constants.md) to
select width-dependent declarations. A layout test should check alignment
as well as pointer width. An ordinary `u64` or `f64` has four-byte ABI
alignment on i686 and eight-byte alignment on the other targets. An i686
64-bit atomic retains eight-byte alignment. On 32-bit ARM the 128-bit
integer types have eight-byte alignment.

## Selecting storage

| Form | Storage and access |
| --- | --- |
| `@packed` on a struct | Consecutive fields, byte alignment, no gaps or tail padding. LLVM loads and stores use alignment one. |
| `@align(N)` on a struct | Minimum alignment in bytes. Choose 1, 2, 4, 8 or 16. Natural field alignment still applies. Size rounds up to a multiple of the final alignment, including for array elements. |
| `union` | All fields start at byte zero. Size and alignment follow the largest field. A read or assignment requires an explicit unsafe block. |
| `name: u16: 3` inside a struct | Three bits of a shared unsigned storage word. The first field occupies the least significant bits. |

Choose one of these four forms per declaration. Alignment can be raised
on ordinary structs, including structs containing records. The current
maximum explicit alignment is 8 bytes on 32-bit ARM and 16 elsewhere.
Packed structs and unions require non-generic
declarations with integer or floating fields of at most 64 bits.
Overlapping storage excludes references, pointers and owners.

## Field operations

```tep
@repr(C)
union Word:
    number: f32
    bits: u32

@repr(C)
struct Flags:
    code: u16: 3
    active: u16: 1
    count: u16: 12

fn show():
    let word = Word(number=1.0)
    unsafe:
        # Both fields span four initialized bytes.
        print(word.bits)
    var flags = Flags(code=5, active=0, count=27)
    flags.active = 1
    print(flags.code)
```

A union constructor takes exactly one named field and initializes the
remaining bytes to zero. Later field writes preserve the bytes outside
that member. When accessing a union supplied by C, ensure every byte
of the selected field is initialized. Initialize the entire word before
copying a union by value inside tep. There is no active-field tag and no
union destructuring pattern.

Bitfields must all have the same type, one of `u8`, `u16`, `u32` and
`u64`. Widths are positive, with a total at most the width of the word.
The constructor clears unused high bits. A field write keeps the low bits
that fit the field and preserves other bits in the word. Reads zero-extend
to the declared type. Read-modify-write operations are ordinary memory
accesses. Use separate device operations or locks where required. The C
caller should initialize the whole word before passing it to tep.

A field in a packed struct, union or bitfield record cannot be borrowed,
even in unsafe code. Copy it to a local to take a reference. Borrowing
the entire initialized record is allowed. An overlapping field assignment
cannot restore a moved record. Reconstruct the whole record first.

## Checking layout

`size_of(T)`, `align_of(T)` and `offset_of(T, field)` produce `usize` in
constant expressions and ordinary bodies. Use a named type or alias.
For a bitfield, the offset is the byte offset of its storage word, zero
in this version. C's `offsetof` cannot be used on bitfields.

The [C probe](../../tests/ffi/representation.c) declares its own equivalent
types and compares sizes, alignment, offsets, field writes and bit patterns
with the [tep library](../../tests/ffi/representation.tep). Run
`cargo test --locked -p tep --test ffi` to build and execute the probes.
Generated headers use GCC-compatible packed and aligned attributes or
MSVC packing pragmas and alignment declarations. A C11 compiler checks
record size, alignment and ordinary field offsets against the emitted
assertions.
C bitfield ordering depends on the ABI and compiler settings. Use explicit
byte encoding for persistent or network formats.
