# Execution, memory and layout

[Handbook](../../README.md) · [Ownership](../reference/ownership.md) · [C interoperability](c-interop.md)

This chapter is a proposed contract for implementors and systems programmers. The safe language must preserve memory validity even when optimizations are enabled. The exact formal alias model remains a release gate. Until it is settled, compiler optimizations must use only guarantees established by the conservative rules below.

## Abstract machine

A running program has allocations, threads and reachable values. An allocation has an identity, byte length, alignment and lifetime. Two allocations may reuse an address at different times without becoming the same allocation. Pointers carry permission to access a particular live allocation. Reconstructing a numeric address alone grants no such permission.

A typed access requires live storage, in-bounds bytes, appropriate alignment, correct initialization and permission for that kind of access. Reading a value additionally requires a valid representation. A write must respect exclusive access and protect other threads from data races. Padding may be uninitialized and cannot be inspected as initialized data.

| Type | Required validity |
| --- | --- |
| Ordinary integer | Every bit pattern of the type's width |
| `bool` | Stored byte zero or one |
| `char` | Valid Unicode scalar in a 32-bit representation |
| Reference | Non-null, aligned, live referent valid for its loan, including zero-length views |
| Raw pointer | May be null or dangling, still subject to rules before access |
| Enum | Valid active variant and valid initialized payload |
| `str` | Valid UTF-8 for the entire view |
| Function pointer | Valid callable target of the matching signature and convention |

No safe operation may construct an invalid value, including transiently during initialization. Compiler-generated initialization tracks the initialized subset until construction succeeds. If evaluation exits normally through `?` mid-construction, destroy only the initialized fields, in reverse evaluation order.

## Storage duration and allocation

See [storage and allocators](allocators.md) for the supported explicit allocation,
initialization and byte transfer APIs. [Device access](hardware.md) has separate
requirements. The remaining paragraphs describe the general design.

An ordinary local denotes a value. Registers, stack slots, elided copies and return slots are implementation choices. Taking a reference requires a stable referent for that loan. Moving an unborrowed value may change its address. To keep a large object's address stable while moving its owner, place it in `Box[T]` and avoid operations moving the contained value out.

- `Box.new(value)` owns storage for one value. `Vec[T]` owns capacity for elements and a logical initialized length. `String` owns a UTF-8 buffer.
- `try_new`, `try_reserve` and `try_push` report allocation or capacity failure. A failed vector growth leaves its original contents and length intact. A failed `try_push` returns the incoming value with the error.
- Infallible allocation failure enters the panic path. A target with no allocator rejects references to allocating facilities at compile or link time.
- An allocation request carries size and power-of-two alignment. Check all size computations before invoking the allocator. A successful allocation must later be released by the matching allocator with its required layout.
- Zero-sized types still have alignment. Multiple logical elements may share an address. A vector of such elements tracks length and destruction count without requiring element storage.
- Slice byte lengths and pointer offsets must fit `isize`. Vector length must fit `usize` even for zero-sized elements. Failure to meet either limit is a capacity error.

An allocation may leak without invalidating other values. A reference-counted cycle is one potential source of a leak. A target may impose stack, address space or object size limits and must report supported static limits in its target description.

## Representation

| Form | Commitment |
| --- | --- |
| Primitive integer | Width in bits from the type name, target byte order |
| `[T; N]` | Consecutive elements, stride `size_of(T)`, alignment of `T` |
| `()` | Size zero, alignment one |
| Sized pointer or reference | One target data pointer on the initial flat-address targets |
| Borrowed slice or text | Carries an address and length, field ordering private |
| Trait object reference | Carries data access and dispatch metadata, ABI private |
| Default struct, tuple or enum | Size and offsets chosen by compiler, valid alignment and nonoverlapping nonzero fields |
| `@repr(C)` struct | Field order, padding, alignment and calling convention classification of the selected target C ABI |
| `@repr(u8)` and wider unsigned forms | Fieldless enum with unsigned representation, starting at zero unless explicitly assigned |

Array size is checked multiplication. An object's size includes trailing padding needed for consecutive elements. A default representation may reorder fields without affecting source evaluation or destruction order. An option over a reference may use an invalid reference representation to encode absence. That optimization is never an ABI promise.

```tep
@repr(C)
pub struct Reading:
    pub tick: u32
    pub value: i16
    pub channel: u8
```

On an illustrative target with field alignments 4, 2 and 1 and aggregate alignment 4, offsets are 0, 4 and 6. The size is 8 including one trailing padding byte. Verify with the target's C compiler. Never serialize this object by copying its raw storage. Choose a byte order and encode each field explicitly.

The experimental compiler accepts `size_of(Reading)`, `align_of(Reading)` and
`offset_of(Reading, channel)` in constant expressions and function bodies. Use a named type or alias as the
first argument. All return `usize`. The first implementation targets x86-64 Linux.
See [layout queries](../../examples/layout.tep) and the [C probe](../../tests/ffi/readings.c).
The C boundary currently accepts pointers to validated records. Passing the record
by value still requires target calling convention classification.

See [explicit layout](layout.md) for packed and aligned records, unions and bitfields. [Enum discriminants](../reference/data.md#explicit-discriminants) can be assigned in a fieldless enum with an unsigned representation. Validate an incoming integer before constructing the enum.

## Unsafe operations

An `unsafe fn` declares caller obligations. Its body still needs explicit `unsafe:` blocks around unchecked operations. A safe function containing such a block must establish the requirements for every safe input. The checker continues enforcing typing, initialization, privacy, ordinary loans and destruction.

```tep
## Caller must supply an aligned pointer to a live initialized u32.
## Reads must be permitted for this call, with no concurrent writer.
unsafe fn read_word(address: *const u32) -> u32:
    unsafe:
        # The caller guarantees a readable initialized word.
        return *address
```

The first unsafe operations are raw dereferences and writes, pointer offset intrinsics with unchecked bounds, creation of references from raw parts, unchecked initialization, volatile device access and calls to unsafe or imported functions. Merely storing, comparing for equality or null-checking a raw pointer is safe.

### Raw access rules

1. Derive pointers from a live allocation or a platform facility explicitly granting access. Preserve origin through offsets. An in-bounds offset may produce the one-past pointer. Do not dereference it.
2. Read only initialized bytes valid for the type. Never read uninitialized padding through a typed byte view. Use explicit unaligned primitives if misalignment is part of a documented format.
3. The development build limits `ptr.write` and `ptr.read` to copyable values without stored references. The caller must establish access and validity. Writing bytes cannot run the destructor of a previous owner.
4. While a shared reference is live, no overlapping write may occur except through approved interior-mutation primitives. An exclusive loan prohibits competing access outside its derivation chain. A raw pointer does not cancel these obligations.
5. Creating a slice from raw parts requires one live allocation, valid element count, nonwrapping extent, alignment, initialization, valid aliasing and a justified lifetime. Adjacent allocations cannot be joined.
6. A device region is valid only through the target-specific device contract. Volatile access alone supplies no synchronization or general memory permission.

Violations can cause undefined behavior. Safe operations such as a failed bounds check, invalid UTF-8 conversion or integer overflow have defined outcomes. The optimizer must not assume those failures impossible simply because the program is written in safe tep.

## Review template for a safe wrapper

Document the owner and lifetime of each address, required initialization, permitted aliasing, synchronization, cleanup on each ordinary exit, panic behavior and the invariant restored before returning. Explain why a safe caller cannot invalidate those assumptions, including through reentrancy or forgotten cleanup. Link a positive boundary test and a negative test of the checked preconditions.

Unresolved details include raw pointer revalidation after reborrows, address exposure, interior mutability and the precise semantics of uninitialized storage. Until specified, keep those capabilities inside audited library code. See [open decisions](../project/decisions.md).
