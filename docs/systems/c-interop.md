# C interoperability

[Handbook](../../README.md) · [Memory](memory.md) · [Migration](../guide/migration.md)

The first integration target is a C-callable library built for one selected target ABI. Existing applications can replace one function at a time. The native tep ABI is private to a toolchain build. A shared header and a documented ownership agreement define the external interface.

## Import a function

Suppose a small C library provides this declaration.

```c
#include <stddef.h>
#include <stdint.h>

uint32_t sensor_sum(const uint8_t *data, size_t len);
```

Its contract must say that `data` is read only for this call, the function accepts all nonempty byte slices, it neither retains nor frees the pointer and its arithmetic returns a defined result for every permitted length. Assume the empty sum is zero.

```tep
@link("sensor")
extern "C" fn sensor_sum(data: *const u8, len: usize) -> u32

pub fn sum(bytes: &[u8]) -> u32:
    if bytes.is_empty():
        return 0
    unsafe:
        # The slice stays live and the library only reads its bytes.
        return sensor_sum(bytes.as_ptr(), bytes.len())
```

A declaration without a body imports a symbol and is always unsafe to call. `@link` requests a target library by logical name. Paths and target-specific linkage belong in the build configuration. The wrapper handles empty input locally and relies on the documented C contract. If that contract changes to retain the address, this wrapper must change too.

## Export a byte-counting routine

Start with ordinary safe logic.

```tep
fn count(data: &[u8], wanted: u8) -> usize:
    var found: usize = 0
    for byte in data:
        if *byte == wanted:
            found += 1
    return found
```

Place the following adapter in the same module, with its imports at the top. Return zero for success, one for a missing required pointer and two for a length outside the supported slice range. Leave the output untouched for errors.

```tep
import core.ptr
import core.slice

## For a supported nonzero len, non-null data must address that many bytes
## of initialized readable storage in one allocation. No concurrent writes.
## A non-null out must point to exclusive aligned writable usize storage
## disjoint from data. The function retains neither pointer.
@export("tep_count_byte")
pub unsafe extern "C" fn count_byte(
    data: *const u8,
    len: usize,
    wanted: u8,
    out: *mut usize,
) -> i32:
    if out.is_null():
        return 1
    if len == 0:
        unsafe:
            # The caller supplies writable output storage.
            ptr.write(out, 0)
        return 0
    if data.is_null():
        return 1
    if len > usize.MAX / 2:
        return 2
    unsafe:
        # The extent is checked. The remaining pointer guarantees
        # come from the caller and the view stays inside this call.
        let bytes: &[u8] = slice.from_raw_parts(data, len)
        ptr.write(out, count(bytes, wanted))
    return 0
```

The matching public header should contain the ownership comment as well as the types.

```c
#ifndef TEP_COUNT_H
#define TEP_COUNT_H
#include <stddef.h>
#include <stdint.h>

/* At lengths 1 through SIZE_MAX/2, non-null data must be readable
   for len bytes in one allocation during this call. Do not modify them.
   NULL data is valid at length zero. Larger lengths are rejected.
   out must be writable, aligned and disjoint from the input.
   On failure, the function leaves *out unchanged. */
int32_t tep_count_byte(const uint8_t *data, size_t len,
                       uint8_t wanted, size_t *out);
#endif
```

Null checks cannot prove that an arbitrary non-null address is alive or correctly aligned. Those remain obligations of a foreign caller. On the initial flat-address targets, half the maximum unsigned pointer-sized integer equals the maximum signed offset. The adapter checks this byte limit before creating the slice. The implementation never forms an empty slice from a null pointer. Each count increment is bounded by `len`, and no allocation or formatting occurs in the adapter.

## Boundary types

| tep declaration | Proposed C spelling | Notes |
| --- | --- | --- |
| `i8` through `i64`, `u8` through `u64` | Matching fixed-width integer typedef | Verify typedef availability on the target |
| `usize` | `size_t` | Require matching width and ABI classification |
| `isize` | `ptrdiff_t` | Require target confirmation |
| `f32`, `f64` | `float`, `double` | Only on targets with matching formats and classification |
| `*const T`, `*mut T` | `const T *`, `T *` | Explicit lifetime, length and ownership contract |
| Unit result | `void` | No unit arguments |
| `@repr(C)` record | Named C struct | Every field recursively compatible, including any fixed array fields |

The initial validator rejects direct boundary use of `bool`, `char`, 128-bit integers, native references, bare arrays as parameters, generics, native enums, slices, owned containers, trait objects and function pointers with incompatible argument or result types. Use integer codes and validate them. A record with explicit representation still needs ABI classification tests for by-value calls. Prefer pointer parameters when support is uncertain.

`extern "C"` selects the target calling convention. An exported body requires `pub` and `@export` with a unique symbol. Imported names default to their declared identifier. Unknown conventions, duplicate symbols and unsupported signatures are compile errors. A generated header may include only fully representable types. Reject silent approximations.

## Check a target ABI

Build the [statistics library](../../examples/portable/shared) for the
same target as the C caller. See [cross-compilation](../tools/cross-compilation.md)
for linker and sysroot selection. Regenerate headers on a target change.

The compiler classifies scalar parameters, results and callback signatures.
For example, the RISC-V 64 ABI sign-extends both signed and unsigned
32-bit arguments to the register width. Narrow C integers on AArch64
Darwin require explicit extension attributes. Windows and AArch64 Linux
use the platform convention without these attributes. Passing a record
by value is rejected. Use a pointer to an explicitly represented record.

The header checks the C pointer width. With C11 or newer it also checks
record size, alignment and ordinary member offsets. These assertions
cannot establish bitfield ordering, function calling convention or
pointer validity. Run `cargo test --locked -p tep_compiler --test targets`
to check generated declarations against Clang's freestanding C frontend.
Use the [platform matrix](../project/platforms.md) to distinguish header
checks from linked calls across the ABI.

For `wasm32-unknown-unknown`, an imported C function names a fixed-signature
host function in `env`. The names `memory`, `tep_alloc` and `tep_free` are
reserved for the module's memory interface. Browser imports cannot be
variadic. Treat a pointer as an offset into one instance's linear memory.

## Ownership patterns

| Foreign contract | Adapter strategy |
| --- | --- |
| Borrow for call | Tie the view to the call and prevent retention |
| Retain until unregister | Own stable storage and a registration guard, establish quiescence before release |
| Transfer to caller | Export a matching destroy operation from the allocating library |
| C allocates and returns | Store the matching C release function in a private owner |
| NUL-terminated input | Validate encoding and interior zeroes, create a terminator, retain backing storage |
| Arbitrary byte output | Use capacity plus written length, validate reported length and initialized prefix |

Never free memory with an unrelated allocator. Avoid sharing vector internals. Opaque handles must specify which functions consume them, how double use is prevented in safe wrappers and whether calls may occur concurrently. A safe callback abstraction must survive forgotten guards. If a library cannot guarantee that no callback will occur after release, it cannot safely lend stack references to that library.

`*const T` and `*mut T` may nest up to depth 16 (for example
`*mut *mut sqlite3` in [taskapi](../../examples/apps/taskapi/src/sqlite.tep)),
and generated headers emit `const`-correct pointer-to-pointer spellings.
[Explicit layouts](layout.md) include C unions, packed and aligned records and bitfields. C macros and C++ exceptions still require shims. No exceptions, panics or nonlocal jumps may unwind across tep frames. A panic terminates the process under this draft.

## Verification matrix

Compile the generated header with the target C compiler. Compare size, alignment and offsets for records. Call in both directions with known values. Exercise the following adapter cases from a C test driver.

| Data | Output | Status | Expected effect |
| --- | --- | --- | --- |
| Null and zero length | Valid | 0 | Write 0 |
| Null and nonzero length | Valid | 1 | Preserve sentinel |
| Valid bytes `[2, 1, 2]`, wanted 2 | Valid | 0 | Write 2 |
| Valid bytes | Null | 1 | No write |
| Non-null input with unsupported length | Valid | 2 | Reject before constructing view |

The last case tests rejection before any dereference. The pointer validity requirement applies to supported nonzero lengths that reach the read. Do not deliberately pass dangling pointers into a native correctness test. For additional checks use an instrumented memory model.

## Callbacks and C strings

An external signature can use a function pointer such as `fn(i32) -> i32`. Arguments and results must be C-compatible. Use a noncapturing function and check the generated header. The [ABI tests](../../tools/tep/tests/ffi.rs) exercise callbacks in both directions. The caller must provide a valid non-null function pointer with the matching ABI and signature. No closure environment is carried.

[The C string example](../../examples/ffi/c_string.tep) builds a `std.ffi.CString` from UTF-8, borrows its `core.ffi.CStr` view and makes an owned copy. Construction rejects an interior NUL. A view from `from_bytes_with_nul` requires exactly one final NUL and borrows the slice. Keep the owner alive for every use of an exported raw pointer. The unsafe raw constructors require immutable readable storage for the full program lifetime. For shorter foreign lifetimes create a scoped slice inside the unsafe wrapper and use the checked slice constructor.

## Opaque handles and variadic imports

```tep
pub opaque struct Sink

@variadic
extern "C" fn snprintf(out: *mut u8, n: usize, format: *const u8) -> i32
```

An opaque declaration creates a nominal forward-declared C struct tag.
Pass `*mut Sink` or `*const Sink` across the boundary. Construction, taking
its size, pointer arithmetic on the incomplete type, dereferencing and
passing it by value are rejected. The foreign library owns the definition
and lifetime. A copied handle does not extend that lifetime.

`@variadic` applies to imported C functions with at least one fixed argument.
Supply the fixed parameters first. Extra `i8`, `u8`, `i16` and `u16` values
promote to C `int`. Extra `f32` values promote to `double`. Larger integers
through 64 bits, `f64` and raw pointers pass unchanged. The unsafe caller
must check the number and promoted types against the callee contract,
including format strings, and ensure any referenced data stays valid.
Variadic exports and first-class variadic function pointers remain unsupported.

[Build the native example](../../examples/systems/native/README.md) for
a static or shared tep library consumed by C. The host supplies an opaque
sink and a `void` callback, calls a tep mapper through a returned function
pointer, and tests a variadic call to libc. Narrow argument and result
extension and C `void` conversion apply to these indirect calls as well as
the exported entry points. Keep callbacks non-null and callable for the
entire period of use, including while their originating library is loaded.
Use `@link("name")` to request a native library. When consuming a static
archive, resolve its imports at the final link.
