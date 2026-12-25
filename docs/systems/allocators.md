# Explicit storage and allocators

[Memory contract](memory.md) · [Collections](collections.md) · [Runnable allocator](../../examples/systems/allocator.tep)

## Choose storage

| Need | Interface | Lifetime and failure |
| --- | --- | --- |
| Stack or other caller-owned bytes | `core.buffer.FixedBuffer.new(&mut bytes)` | Exclusive borrow of initialized storage. `take(count)` returns an optional mutable slice, `reset()` rewinds the cursor. |
| Aligned byte collection | `std.memory.ByteVec.new(size, alignment)` | Owns one allocation of fixed capacity. Construction returns an option. Drop releases it once. |
| Many short-lived regions | `std.memory.Arena.new(capacity, alignment)` | Bumps through one owned block. `reserve(count, align)` returns an aligned region's starting byte offset or `None`. Reset invalidates all logical offsets. |
| Uniform reusable slots | `std.memory.Pool.new(width)` | 64 zeroed-on-acquisition slots, each `width` bytes. Acquisition returns an optional slot number. A full pool stays usable. |

```tep
import core.buffer

fn main():
    var bytes: [u8; 4] = [0, 0, 0, 0]
    var scratch = buffer.FixedBuffer.new(&mut bytes)
    let first = scratch.take(3).expect("three bytes")
    first[2] = 42
    assert(scratch.take(2).is_none())
    scratch.reset()
    assert(scratch.take(4).expect("whole buffer")[2] == 42)
```

The stack example uses an ordinary local array and needs no allocator. The
mutable result keeps the cursor exclusively borrowed until its last use.
Reset keeps the bytes. Initialization of a heap `ByteVec` is different.
Storage starts unreadable. `push` and `append` extend its initialized prefix
and return false on insufficient space, leaving the old contents unchanged.
`get` and `pop` return options. No operation publishes uninitialized bytes.

`Arena` zeroes padding and the reserved region. Access checks the current
initialized prefix. `Pool` checks both occupancy and byte index, and rejects a
second release of a free slot. Offsets and slot numbers are ordinary indices.
They cannot distinguish a recycled region from its previous occupant.
Do not reuse them across reset or release. These collections store bytes,
with no implicit placement or destruction of arbitrary owners.

## Raw allocation

Import `core.ptr`. The following allocation operations require the hosted
standard library, including the allocation registry. Storage is uninitialized.

* `ptr.allocate(size, alignment)` returns `*mut u8`. Zero size, invalid
  alignment, sizes outside the signed pointer range and allocation failure
  yield null. Use a nonzero power of two for alignment. Keep the original base.
* `ptr.remaining(p)` reports the bytes from an address to the end of a
  registered live block, or zero for unknown or one-past addresses. The
  registry checks numeric ranges under a mutex. It cannot establish ownership,
  initialization, identity after address reuse or future liveness.
* Inside `unsafe:`, `ptr.deallocate(base)` releases the original allocation.
  A null base is a no-op. Finish all uses first. The runtime diagnoses an
  unknown base. Never transfer a foreign allocation to this function.
* `memory.ByteVec.adopt(base)` is an unsafe transfer of a fresh, exclusively
  owned registered allocation. Use only its original base. The collection
  starts with length zero and takes over destruction.

## Select an allocator

The [page allocator](../../examples/systems/allocator.tep) accepts requests
up to 4 KiB. It uses C aligned allocation and a matching release callback.
Run it with `tep run examples/systems/allocator.tep`.

Inside an unsafe block, `ptr.set_allocator(allocate, release)` changes the
process-wide default for subsequent explicit allocations, including
`ByteVec`, `Arena` and `Pool`. `ptr.reset_allocator()` restores the system
default. Use `ptr.allocate_in(size, alignment, allocate, release)` for one
local allocation. Each block retains its original release callback. Existing
`Vec`, `String`, `Box`, runtime metadata and scheduler allocations continue
to use their original allocation paths.

The allocator has type `fn(usize, usize) -> *mut u8`. The release argument
must name an `unsafe fn(*mut u8) -> i32`. Return zero on successful release.
The compiler accepts that unsafe function only as the release argument.
Callbacks must stay loaded, support concurrent use, preserve alignment,
supply fresh writable regions at least as large as requested or null on
failure, and never unwind. Do not recursively call the default allocator from
its own allocation callback. The registry calls user code outside its lock.

## Collections backed by caller-selected storage

`Arena.from_storage(block)`, `Pool.from_storage(block, width)` and
`ByteDeque.from_storage(block)` take ownership of a `ByteVec`. This lets
the caller use a block from `ptr.allocate_in` through the existing unsafe
`ByteVec.adopt` boundary. The collection keeps its block's original
release callback. The transfer discards any previous contents. An arena
starts empty, a pool zeroes each acquired slot and a deque zeroes its
whole block once. A pool requires space for 64 slots of positive width.
On failure it returns None and drops the supplied block.

```tep
import std.memory

fn main():
    let block = memory.ByteVec.new(4, 1).expect("storage")
    var queue = memory.ByteDeque.from_storage(block)
    assert(queue.push_back(9))
    assert(queue.push_front(2))
    print(queue.pop_front().expect("first"))
    print(queue.pop_back().expect("last"))
```

The [ring buffer test](../../tests/runtime/allocator_queue.tep) exercises
wraparound and capacity errors. Both pushes take constant time and return
false without changing a full deque. Both pops return None when empty.
`get(index)` indexes from the front. Capacity is fixed, and the queue
neither resizes nor allocates another block. These APIs cover bytes.
General allocator parameters on Vec, String and maps remain open.

## Transfer bytes

The following operations are unsafe. Validate complete source and destination
ranges, lengths, initialization and access rights before calling them.

| Operation | Behavior |
| --- | --- |
| `ptr.copy(dst, src, n)` | Copy disjoint byte regions |
| `ptr.move_bytes(dst, src, n)` | Copy with possible overlap |
| `ptr.fill(dst, byte, n)` | Initialize or overwrite bytes |
| `ptr.compare(a, b, n)` | Lexicographic unsigned byte order, returning -1, 0 or 1 |
| `ptr.read_unaligned(p)`, `ptr.write_unaligned(p, value)` | Transfer an integer with byte alignment |

`ptr.cast(p)` requires an explicit raw pointer result type and cannot add
write access. `ptr.address(p)` exposes a numeric address. Neither grants
permission to use that address. The [BMP reader](../../examples/systems/binary.tep)
checks file extent before loading each unaligned word. `core.bytes` supplies
`swap`, `from_le`, `to_le`, `from_be` and `to_be` for typed integers.
All current targets are little-endian.

## Check unsafe code

Run `tep interpret tests/runtime/storage.tep` to exercise the Rust memory
model. Explicit blocks have distinct virtual identities and a per-byte
initialization map. The interpreter diagnoses invalid extents, alignment,
uninitialized reads, overlapping disjoint copies, stale accesses, invalid
frees and unreleased blocks. Reconstructing an address from an integer
does not recreate its permission. Each allocation is limited to 16 MiB
and charged against the execution budget. The model supports integer access
to explicit blocks. Custom callbacks, foreign pointers, ordinary borrowed
storage converted to raw pointers and device operations require separate
native or emulated checks. The native backend supplies fewer dynamic checks.
An unsafe caller retains all obligations in the [raw access rules](memory.md#raw-access-rules).
