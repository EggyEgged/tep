# Collections and integer sorting in dev.5

[Public API](../systems/collections.md) · [Exploratory measurements](../../benchmarks/v09/results/linux-x64-dev5/collections-pilots.json.gz) · [Bulk operations](../../benchmarks/v09/results/linux-x64-dev5/collections-bulk.json.gz) · [Sorting workload](../../benchmarks/v09/dev5/collections_sort.py)

## What the profiles suggested

These are **development pilots** on logical CPU 6 of the Linux x86-64
host. They used optimized program code produced by a private development
driver, a fixed physical placement per build and variable input seeds.
Other compilation was possible. The release matrix and independent
rerun determine competitive outcomes. The measurements below are
descriptive medians, with no additional wins credited.

| Question | Priorities, highest first | Lower bound or budget |
|---|---|---|
| Why did sorting 4,096 values take 190 µs? | Remove comparisons on dense integers, recognize runs, partition with branchless moves, specialize primitive deduplication, consider SIMD | One read and write of 32 KiB each is 2.18 µs at a modeled 30 GB/s. Counting, allocation, input generation and the checksum add work. |
| How much of hash lookup is table setup? | Coalesce fieldless pushes, borrow string queries, separate control bytes, group probes with SIMD, re-evaluate displacement | Initializing 2,048 32-byte slots requires 64 KiB under the existing representation, about 2.18 µs at the same modeled bandwidth. Clang's table has 24-byte slots for two word-sized fields. |
| Can queue and heap insertion reuse memory? | Adopt an input owner, rebuild bottom-up, avoid reserve calls on occupied capacity, initialize vacant runs in bulk | A materialized 16,384-word batch already occupies 131,072 B. No additional heap allocation is needed to heapify it. |
| Can iteration skip snapshots? | Use lazy shared iterators, use direct mutable callbacks, attempt disjoint mutable cursor collection, evaluate arena layout | The current mutable iterator API exposes a vector owner. A snapshot of 1,024 pairs of references costs at least 16,384 B on this target. |

The bandwidth figures are illustrative streaming budgets. Hot cache
traffic, repeated reads, allocator cost and scheduling make them unsuitable
as strict machine-specific limits.

## Sort and deduplication

[Specialization](../../compiler/tep_compiler/src/check/specialize.rs)
records the compiler-supplied method identity and the concrete integer
type. The [backend](../../compiler/tep_llvm/src/emit/mod.rs) uses that
evidence only for optimized, hosted, non-Wasm code. Manual comparators,
user types, i128 and u128, the interpreter and other targets keep their
existing implementations. Equal integers have identical representations
and carry no separate payload. Permuting them cannot change a stable
sort result. Deduplication preserves the first element of each successive
run, including when the same key reappears after a different key. Vector
capacity stays unchanged. No user comparison, drop or callback is elided.

The [runtime](../../runtime/sort.inc) uses one unsigned implementation
per width. XOR with the sign bit maps signed comparison to unsigned order.

1. One ordered run returns directly. A descending run reverses once.
   Two ascending runs with the entire suffix at or below the prefix
   rotate by three reversals. The complete second run is checked.
2. At 128 through 2³² − 1 elements, measure the exact min/max span.
   A span below 1,024 and at most n permits direct counting. For spans
   from 1,024 through 262,143 and floor(span / 2) ≤ n, an in-place
   most-significant-digit partition groups 1,024-key ranges. Each
   bucket's exclusive end comes from a prefix count. Each swap places
   one value at the next available position of a later bucket. Earlier
   buckets are already full. Each cursor advances at most its bucket
   length, so total work is linear. Per-bucket counting restores the
   low digit. Counts fit u32 by the outer length guard. Scratch size
   is independent of input length.
3. The remaining path partitions around the median of three. One
   temporarily held item makes each split a pair of unconditional stores
   and a predicate increment. An empty lower partition proves the pivot
   is the minimum, so all copies can be removed in one pass. A split
   with a side smaller than floor(n / 8) consumes one of floor(log₂ n)
   credits. Once depleted, heap sorting bounds the remaining work.
   Every other split removes a fixed fraction of the active length.
   Thus a path has O(log n) partition stages, and the worst-case total is
   O(n log n). Recursion processes only the smaller half and the larger
   side continues by loop. Insertion sort is bounded to 20 elements.
4. The integer deduplication loop loads the next source before writing.
   The write cursor never exceeds the read cursor. The previous source
   value stays in a register. Compaction ends by publishing the new length.

### Measured progression

The 4,096-element portable sort/dedup pilot used nine interleaved
processes per version. Retired instructions, cycles and misses are per
complete invocation.

| Implementation | µs | Instructions | Cycles | Branch misses |
|---|---:|---:|---:|---:|
| dev.4 | 190.15 | 1,063,448 | 699,078 | 16,432 |
| Integer sort | 20.32 | 321,382 | 76,280 | 192 |
| Integer sort and dedup | 14.79 | 267,286 | 56,101 | 17 |
| GCC | 182.89 | 1,480,626 | 677,921 | 9,485 |
| Clang | 192.40 | 1,424,921 | 715,443 | 9,336 |
| Rust | 37.31 | 576,186 | 141,212 | 204 |

After the first 9.36× improvement, linked disassembly still showed
a call into generic `Vec.dedup_by` with an equality closure. Removing
that call for integers saved a further 1.37×. A six-wide retire model
puts the resulting 267,286 instructions at an optimistic 44,548 cycles,
versus 56,101 observed. These control builds use the unchanged suite's
C qsort and Rust standard sort. The extra study below gives both C
compilers access to the **same adaptive algorithm** as tep.

At n = 16,384 a five-round development run found that rotated,
nearly sorted and organ-pipe inputs still took 482.55, 487.47 and
531.79 µs. A second five-round run with the high-digit pass brought
these to 176.19, 158.54 and 156.64 µs. At n = 4,096 the rotated case
had regressed from 77.59 to 105.07 µs in the first version. Recognizing
two disjoint ascending runs brought it to 13.65 µs in a subsequent
20-round pilot. At n = 16,384 this version took 55.53 µs for rotation
and 47.30 µs for duplicate-heavy input. Uniform random data still cost
309.19 µs versus Rust's 190.87. The tep profile recorded 3.41 million
instructions and 17,580 branch misses, compared with 694 thousand
instructions and 72 misses on duplicates. Broad-key partitioning
and insertion remain candidates for block and SIMD experiments. No
separate vector instruction set or unmeasured network was required.

### Stack and storage

A Clang `-O3 -fstack-usage` audit showed a 4,168 B entry frame before
outlining the count helper. The final frames below are static compiler
reports on x86-64. No temporary allocation is made on the heap.

| Width | Entry | Count | Radix | Per partition | Dedup |
|---|---:|---:|---:|---:|---:|
| 8 | 32 | 1,112 | unused | 56 | 0 |
| 16 | 32 | 4,152 | 2,120 | 56 | 0 |
| 32, 64 | 40 | 4,152 | 2,120 | 56 | 0 |

Entry plus radix plus count sum to 6,312 B in the largest combination.
Accounting for a return address on each x86-64 call adds 24 B.
The partition path never calls radix or count. Even a conservative 64
partition frames at 56 B each plus return addresses and entry stay below
the radix path on this build. These are helper bounds, excluding the
caller, C library routines, sanitizers and platform-dependent prologues.
The implementation uses more stack than dev.4's three explicit
64-word sort arrays on the dense path. The extra storage prevents an
input-sized heap buffer.

## Tables, queues and heaps

* The [range proof](../../compiler/tep_llvm/src/emit/ranges.rs) accepts
  fieldless enum constructors. For an exact index binding, local vector
  borrow, ordinary first variant without payload, and push, the emitter
  zeroes all but the final iteration together. The final iteration runs
  normally to preserve outgoing locals. The capacity guard proves all
  requested bytes fit. Without sufficient room the original checked path
  executes. Explicit representations retain their discriminants.
  The primary benefit is a single bulk write of vacant slots, with
  one remaining ordinary push. It still touches the full allocation.
* At 1,024 keys, portable hash-map lookup took 11.47 → 11.60 → 8.98 µs
  as the guarded variant loop and then bulk initialization were added.
  Its instruction count fell from 174,132 to 151,638. The 2,048-key
  set regressed 30.87 → 43.61 µs while retiring fewer instructions
  (327,608 → 286,682). Branch misses increased from 777 to 2,248.
  The mechanism agrees with earlier placement sensitivity but doesn't
  isolate a cause. No table layout or executable padding was selected
  using these results.
* Borrowed string lookup uses the exact FNV byte recurrence and final
  SplitMix permutation of the existing map. The lowercase form folds
  ASCII on the query side only. A matching hash always requires byte
  equality. A miss allocates the canonical key, growing only when the
  75% limit requires it. Existing table order, original key identity,
  backward-shift deletion and transactional allocation are unchanged.
  A separate control array could reduce cache traffic, but adds another
  allocation or requires a new jointly owned layout. Replacing the full
  cached hash with a short fingerprint may also change user equality
  calls. Neither change ships here.
* Deque insertion now enters reserve only when full, and the vacant tail
  is a counted range. The 8,192-item pilot went 44.00 → 35.62 → 29.87 µs,
  with 938,575 → 705,109 → 651,889 instructions. The Option representation
  retains explicit initialization and destruction. The C control's
  one-word ring still has half the requested bytes per slot.
* `BinaryHeap.extend` takes ownership of an incoming batch. An empty heap
  adopts the allocation and heapifies bottom-up. Parents are processed
  only once their children are heaps. The sum of downward path lengths
  is O(n). Small batches on existing heaps use individual repair paths.
  The older `from_vec` already supplied the empty-case performance.

The separate 15-round API comparison measures one optimized build.
Input preparation and final destruction are included. Heap construction
consumes up to 32 maxima. The text workload uses eight repeated words,
including empty and non-ASCII cases.

| Workload at 16,384 | Median µs | Requests | Cumulative B |
|---|---:|---:|---:|
| Batch then individual pushes | 116.02 | 16 | 393,208 |
| Batch then extend | 36.64 | 1 | 131,072 |
| Batch then from_vec | 37.78 | 1 | 131,072 |
| Owned lowercase query | 561.02 | 14,337 | 45,440 |
| Borrowed lowercase query | 118.32 | 5 | 396 |

The single allocation in both bulk paths is the input vector itself.
The borrowed path retains four nonempty keys and one table allocation.
The empty key requires no storage. Mutable map iteration by collecting
directly from a mutable cursor was rejected by the borrow checker when
references outlived each iteration. The recursive disjoint split remains
in place. No weakening of alias checks was made. The AVL arena and
generic vector growth policy are unchanged. The ordered-map pilot at
2,048 entries retired 2.56 million instructions versus Rust's 1.08
million. Smaller arena links need a strategy for sizes above u32 and
a way to preserve traversal and drop order.

## Verification and reproduction

```sh
d=target/dev5/collections
mkdir -p "$d"
cargo test --locked -p tep --test dev5_collections
clang -std=c17 -O2 -Wall -Wextra -Werror -fsanitize=address,undefined \
    -fno-sanitize-recover=all tests/runtime/integer_sort.c -o "$d/sortcheck"
ASAN_OPTIONS=detect_leaks=1 "$d/sortcheck"
clang -O3 -ffunction-sections -fstack-usage -c runtime/host.c -o "$d/stack.o"
python3 benchmarks/v09/dev5/collections_sort.py --out "$d/repeat-sort.json.gz"
python3 benchmarks/v09/dev5/collections_bulk.py --out "$d/repeat-bulk.json.gz"
```

The sanitizer [oracle](../../tests/runtime/integer_sort.c) checked 9,528
cases across four widths and both signs. It compares each output element
against independent libc qsort, checks deduplication, verifies unchanged
capacity and uses guard bytes after the initialized region. It includes
empty and tiny sizes, crossover boundaries, repeated values, signed
extremes, rotations, skew, adversarial patterns, and random inputs up
to 262,144 elements. The [tep tests](../../tests/runtime/dev5_collections.tep)
and [driver test](../../tools/tep/tests/dev5_collections.rs) exercise the
interpreter, optimized native code, emitted IR, user ordering, stable
ties, custom enum discriminants, capacity fallbacks and owned data.

The pilot archive's `collections` section stores nine rounds per stage.
The key `tep` there denotes the original dev.4 executable. Stage names
`sort`, `dedup`, and `fill` denote successive development variants.
Vectors hold per-call nanoseconds, cycles, instructions, branch misses and
cache misses, with seeds 200 + 187r for r = 0 through 8. Each process
used two warmups and max(6, floor(65536/n)) batched calls. The
`distributions` section stores the first, radix and run-recognition
studies before the final stack change. Here `tep` denotes a candidate.
Both supplementary drivers retain seeds, checksums or independent
oracles, shuffled order, compile commands and batch lengths. Timing
vectors contain batch ns, first-call ns and available hardware counters
for the batch. Allocation runs are separate. Interim binaries are local
experiments and do not serve as release references.
