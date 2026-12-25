# Explicit record layout on x86-64

[Memory](memory.md) · [C interoperability](c-interop.md) · [Data declarations](../reference/data.md)

Run `tep run examples/systems/layout.tep` or `tep interpret examples/systems/layout.tep`.
The implementation targets little-endian x86-64 with the System V C ABI.
Use `@repr(C)` on each record that crosses the C boundary. Pass records by
pointer. A C ABI for aggregate parameters and results by value is still open.

## Selecting storage

| Form | Storage and access |
| --- | --- |
| `@packed` on a struct | Consecutive fields, byte alignment, no gaps or tail padding. LLVM loads and stores use alignment one. |
| `@align(N)` on a struct | Minimum alignment in bytes. Choose 1, 2, 4, 8 or 16. Natural field alignment still applies. Size rounds up to a multiple of the final alignment, including for array elements. |
| `union` | All fields start at byte zero. Size and alignment follow the largest field. A read or assignment requires an explicit unsafe block. |
| `name: u16: 3` inside a struct | Three bits of a shared unsigned storage word. The first field occupies the least significant bits. |

Choose one of these four forms per declaration. Alignment can be raised
on ordinary structs, including structs containing records. The current
limit of 16 bytes keeps the required alignment within the default
allocator's guarantee. Packed structs and unions require non-generic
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
The generated header uses GCC-compatible packed and aligned attributes.
C bitfield ordering depends on the ABI and compiler settings. Use explicit
byte encoding for persistent or network formats.
