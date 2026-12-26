# Memory in tep 0.9.0-dev.6

[Study](DEV6.md) · [Per-kernel measurements](../../benchmarks/v09/results/linux-x64-dev6/measurements.csv) · [Long-run checkpoints](../../benchmarks/v09/results/linux-x64-dev6/retention.json.gz) · [Previous study](#historical-study--090-dev5)

## Results relative to dev.5

The 516 primary comparisons had **78 lower peaks, 438 equal peaks and
zero higher peaks** in live requested heap. Cumulative requested bytes
had the same counts. RSS improved in 12 comparisons and was unresolved
in 504. Against all three C and Rust builds, live heap was strictly lower
in 24, equal in 294 and higher in 198. No row established lower RSS
than all three. No row satisfied the strict joint criterion against them.

These measures answer different questions. A requested byte can be freed
before the high-water mark. A freed block can remain in an allocator
arena. RSS includes live pages used by the process, stacks, code and
libraries, with accounting at the OS page granularity. The code below
the [dev.5 study](#historical-study--090-dev5) describes the inherited
census. The core suite reports three complete heap probes and 20 separate
uninstrumented RSS observations per implementation and row. Peak ranges
are empirical, including allocator-dependent schedules. The scripts
suppress comparisons with unmatched deallocations.

### Private representations on Linux x86-64

| Object or workload | dev.5 | dev.6 | What the charge includes |
|---|---:|---:|---|
| Spawned task header | 152 B | 112 B | Waker and state, before variable storage |
| Simple one-yield frame | 48 B | 16 B | The public two-word future stays 16 B |
| Cancellation token | 112 B | 40 B | Add 80 B when the registry is needed |
| Poll context on stack | 16 B | 24 B | Carries cooperative yield state |
| Directly awaited ready or yielding scalar children, 32,768 calls | 32,771 allocations | 3 allocations | Whole harness including root and runtime |
| Spawn and join, 128 tasks | 28,752 B | 19,416 B | Peak live, 260 requests in both versions |
| Parent and 2,048 cancellation children | 247,688 B | 100,232 B | Peak live, 2,056 requests in both versions |
| Two-worker integer sort, 8,192 keys | 131,984 B | 65,968 B | Includes input and worker setup |
| Two-worker pool, 256 tasks | 47,120 B | 26,640 B | Peak live, 524 requests in both versions |
| Bounded transfer, 2,048 messages | 2,648 B | 2,616 B | Eight requests fall to seven |

The last five rows use the portable historical links. See the
[async layout and ownership audit](ASYNC6.md) and the
[channel and worker census](CONCURRENCY.md) for separate controls.
Moving the cancellation registry off leaf tokens costs an additional
allocation and eight net bytes on each internal node. The historical
cancellation kernel measures the leaf-heavy case.
A deep chain has different costs. Inline child storage is paid by each
parent. Only scalar leaves with a bounded layout are eligible. Captures
whose lifetimes require owned storage retain their general path.

### Connections, pages and retained storage

The [socket census](../../benchmarks/v09/dev6/net/census.json) measures
linked allocation traffic separately from timed requests. At 1,024
connected HTTP sessions, subtracting the cold process leaves 17,720 B
per connection in dev.5 and 17,459 B in dev.6. Two suspended frames
alone total 16,864 B in dev.6. This is a stronger next target than the
56-byte descriptor entry. The submission path also trades extra index
buckets for shorter readiness lookups.

While serving live sockets, peak tracked heap fell from 18,168,242 to
17,899,859 B. At the post-close sample, tracked live storage increased
from 29,728 to 33,071 B. In an independent three-wave run of 1,024
clients per wave, dev.6 returned to seven descriptors and retained
20,320 KiB RSS one second after the last disconnect. The cold process
was 2,460 KiB. Reusable timer and descriptor indexes account for 11,776
additional live bytes. They do not explain the entire resident set.
The measured plateau cannot establish bounded growth for every allocator,
load pattern or connection count. See [the churn data](../../benchmarks/v09/dev6/net/churn.json).

### Concurrent programs

The number of simultaneously active workers changes how many buffers
are live at once. Three initial runs per revision across 24 whole-program
cases gave four lower peaks, four higher, four ties and 12 overlapping
ranges. Another 100 invocations per revision and case, alternating order,
left **three lower peaks, three ties and 18 overlapping ranges**. All
three improvements were bounded pipelines, down 32 B. None of the four
initial losses separated again. The [two sets of decisions](../../benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md#concurrent-allocation-ranges)
stay separate. The extended ranges are observed minima and maxima, with
no statistical guarantee of covering a future run.

Cumulative requests in the extended runs fell in ten cases and stayed
equal in 12. Searching 65,536 lines cost 43 extra bytes and the held-out
32,768-line input cost 200 extra bytes. Bulk appends can land on different
growth boundaries in the temporary buffer for a line split by a refill.
Fewer allocation calls can coincide with more bytes requested. See the
[initial census](../../benchmarks/v09/results/linux-x64-dev6/app-heap.json.gz)
and the [extended census](../../benchmarks/v09/results/linux-x64-dev6/app-recheck.json.gz).

### Repeated execution and teardown

Each [series](../../benchmarks/v09/dev6/retention.py) runs in one
process, checks the result of every complete kernel call and samples
after teardown. The RSS columns give the first warmed and last readings
from Linux `smaps_rollup` in KiB. A separately linked allocation probe
gives final live requested bytes. The two probes ran the same work.

| Kernel | N per call | Calls | dev.5 RSS KiB | dev.5 live B | dev.6 RSS KiB | dev.6 live B |
|---|---:|---:|---:|---:|---:|---:|
| async_spawn_yield | 2,048 | 2,048 | 2,756 → 2,756 | 0 | 2,928 → 2,928 | 0 |
| bounded_channel | 2,048 | 512 | 2,936 → 2,944 | 1,536 | 2,916 → 2,924 | 1,536 |
| buffered_lines | 16,384 | 256 | 2,604 → 2,608 | 0 | 2,724 → 2,728 | 0 |
| cancel_child | 2,048 | 2,048 | 3,236 → 3,240 | 1,536 | 3,032 → 3,032 | 1,536 |
| future_poll | 2,048 | 2,048 | 2,600 → 2,604 | 0 | 2,688 → 2,692 | 0 |
| thread_pool | 128 | 512 | 2,992 → 3,000 | 1,536 | 2,932 → 2,948 | 1,536 |

The 1,536 B in three workloads was one live allocation at every
checkpoint from the first call onward, in both builds. The probe
does not identify its owner. Every post-call sample had one thread,
three file descriptors and zero unknown frees across the two probes.
After 4,194,304 spawn, yield and join operations, the tracked live count
was zero even though the final dev.6 process occupied 172 KiB more than
the dev.5 process in this series. Within a series the largest observed
increase after warming was 16 KiB. These traces test growth over the
recorded runs. Use the repeated primary RSS observations for comparisons
between binaries.

### Scope of the remaining gaps

The largest core heap deficits against the minimum control include
file round trips at 131,072 B of payload (+131,090 B), the 4,096-entry
hash collections (+122,864 B) and 2,048 cancellation children (+67,448 B).
File buffers coexist across the round trip. Hash tables pay for spare
capacity, keys, metadata and values. The narrower cancellation controls
use parent links without a full concurrent waiter registry. Timing and
space rankings remain separate even when those abstractions differ.

The [linked stack reports](../../benchmarks/v09/results/linux-x64-dev6/diagnostics.json.gz)
describe individual frames. Total stack depth across worker threads is unknown.
The sampled stack column observes the calling thread at selected calls.
Unobserved library allocation, kernel socket buffers, thread reservations,
TLS state and inlined copies cannot be inferred from the wrapped counters.

## Historical study · 0.9.0-dev.5

[Study](DEV5.md) · [Accounting code](../../benchmarks/v09/dev5/heap.c) · [All measurements](../../benchmarks/v09/results/linux-x64-dev5/measurements.csv) · [Method](../../benchmarks/v09/dev5/README.md)

## What changed relative to dev.4

Peak live requested storage declined in 18 of 516 comparisons, tied at
a constant value in 476, and had overlapping, variable ranges in 22.
No separated increase was observed. Cumulative requested bytes fell
in 18 and tied in 498. Peak RSS was lower in four and unresolved in
512. The median over the 516 row medians was 16,384 B of live heap
in both versions, and 2,439 → 2,408 KiB of RSS. These give equal
weight to unrelated sizes and workloads. They do not predict the
working set of an application.

| Portable case | Requests, dev.4 → dev.5 | Cumulative B | Peak live B | Smallest control peak B |
|---|---:|---:|---:|---:|
| 256 interpolations | 778 → 0 | 4,716 → 0 | 12 → 0 | 0 |
| JSON, 128 integers | 291 → 15 | 48,155 → 3,336 | 16,813 → 2,308 | 2,560 |
| CSV, 128 rows | 595 → 533 | 21,819 → 21,633 | 16,920 → 16,856 | 15,456 |
| 1,024 integers sorted and deduplicated | 1 → 1 | 8,192 → 8,192 | 8,192 → 8,192 | 8,192 |
| 1,024 text fragments | 11 → 11 | 14,329 → 14,329 | 7,168 → 7,168 | 8,192 |

The three strict live-heap wins across every size and profile were
string construction, substring search and the JSON round trip. All
six format rows tied the lowest live peak at zero. Frame storage still
matters. The interpolation case needs 42 bytes of temporary payload.
The compiler caps added payload at 256 bytes per function before
inlining. An adaptive integer sort can use 6,312 bytes in its nested
entry, radix and count frames before return addresses in the portable
Clang report. See [frame details](DEV5_COLLECTIONS.md#stack-and-storage)
and the [IR and frame archive](../../benchmarks/v09/results/linux-x64-dev5/diagnostics.json.gz).
A stack sample at a wrapped call cannot detect every deeper helper.

## Restoring the 18 missing comparisons

In dev.4, buffered lines, file round trips and directory round trips
each lost both C measurements at three sizes and two profiles. C callers
released storage acquired inside libc. The old probe observed the frees
but missed the acquisition. The new probe adds the returned NUL-terminated
extent after successful asprintf and the capacity that glibc returns
through getline's underlying __getdelim. It removes old storage before
a possible relocation, reattaches it after the call and suppresses a new
request when the same pointer and capacity are reused. The synthetic
ten-round test observed 20 requests, 1,250 cumulative B, 125 peak B,
zero retained B and no unknown frees.

All 13,932 one-call census runs had zero unknown frees. Every main
row now has a comparable observed range. These are client-visible
requests, with no claim to measure libc's transient buffers, dynamic
library internals, physical movement or process-wide allocations.
At the portable base size, C's observable peaks were 138 B for lines,
32,787 B for file round trips and 18 B for directory round trips.
The corresponding tep peaks were 16,417, 65,571 and 191 B.
Filling the gap exposes 18 losses to the lowest control. The original
records remain intact.

The raw `allocations` and `allocated_bytes` fields are the historical
direct-only pilot counts. The dev.5 CSV and dashboard use the extended
probe's median `calls` and `bytes`. No probe enters a timed link.
The same logical 6,144 bytes of text construction produced 6,144
external copy-call bytes in dev.4 and zero in dev.5 because LLVM
inlined those short copies. This does **not** eliminate the underlying
data movement. On the portable 64 KiB, eight-round memory tests the
observed logical rates were 94.1 GB/s for combined reads and writes
and 61.1 GB/s for fill. These are cache-sensitive workload rates.
The host's memory-controller traffic was unavailable.

## Retention and RSS

Median peak allocator slack was 16 B across the tep rows. The largest
observed row median was 65,544 B. Median live client bytes at return
were zero. Six threaded workload families retained 1,536 B per invocation
in the one-call probe, as in the earlier runtime. Arena size, free
non-top bytes, mapped pages, in-use bytes and resized payload are
available per measurement. None is a direct fragmentation or leak count.
The repeated cache and application results appear in the
[supplement](../../benchmarks/v09/reports/linux-x64-dev5/SUPPLEMENT.md).
Only a separated RSS interval demonstrates a strict reduction. The
64 KiB non-inferiority test is an additional, less restrictive question.

---

## Historical study · 0.9.0-dev.4

[Results](DEV4.md) · [Reproduce](../../benchmarks/v09/dev4/README.md) · [All observations](../../benchmarks/v09/results/linux-x64-dev4/measurements.csv) · [Private layouts and stack](../../benchmarks/v09/results/linux-x64-dev4/objects.txt)

## What an allocation saves

A cooperative yield has two externally observable steps. It wakes the
current waker and returns Pending. Its next poll is Ready. For a direct
await, the parent's resume state already distinguishes those steps.
The additional storage floor is **zero bytes per suspension**, even
when the surrounding function contains a loop. A separately stored
or escaping yield still has a handle and a destructor. The compiler
matches the checked intrinsic or a complete forwarding body. Merely
naming a function `yield_now` has no effect.

Other child futures already have stationary storage within the parent.
While suspended, the moved local cannot be reused by any instruction.
The state selects the sole pending child for cancellation. Removing
the second copy saves two pointer slots per syntactic await, before
padding. This is safe across polls where a caller-stack temporary would
expire. The ordinary ownership cleanup remains responsible for other
initialized locals. The public future pair, vector header, enum layouts,
and foreign function signatures remain unchanged.

### Linux x86-64 private layouts

| Object | dev.3 B | dev.4 B | Additional costs and lifetime |
|---|---:|---:|---|
| Pool task | 152 | 144 | Small captures occupy the pointer slot. Ordinary result bytes follow the task. |
| Async task | 160 | 152 | Includes the embedded waker. Charge inline result bytes separately. |
| Root waiter | 120 | 128 | Previously required a separate 24-byte waker. |
| Waker | 24 | 16 | Included in the two preceding dev.4 owner sizes. |
| Cancellation token | 104 | 112 | Previously a linked child also needed a 40-byte list node. A standalone root costs 8 bytes more. |
| Runtime | 584 | 584 | An additional 512-byte descriptor table now waits for first registration. |
| Buffer | 24 | 24 | Length, capacity and data pointer, excluding the backing allocation. |

The pool uses a single zeroed allocation for its task and normally aligned
result, with a size overflow check. A pointer-sized capture fits in the
existing slot when alignment permits. Larger captures die as soon as
the callback finishes, even with a long-lived result handle. A separately
aligned allocation remains available. Failed submission frees construction
storage without dropping the caller's values. A joined handle transfers
its result. Only the discarded-result path runs the result destructor.

An escaping waker retains its pinned owner. Borrowing a waker for a poll
does not extend its lifetime. A current-thread root waking itself can
publish notification without a reactor write. Other wake sources use
the thread-safe path. The reactor is rearmed before checking timers,
root notification and the ready queue for a possible sleep. Task budgets
still bound queue draining. Cancellation links are detached under the
parent mutex. A retained detached child provides its own traversal link.
Releasing the last descendant iterates up the chain without recursion.

### Stack and allocation choices

Clang O3 static frames, in bytes, on the same host.

| Function | dev.3 | dev.4 |
|---|---:|---:|
| Runtime block_on | 120 | 120 |
| Async task runner | 56 | 40 |
| Cancel token | 360 | 344 |
| Pool enqueue | 72 | 72 |
| Binary64 parser | 136 | 136 |
| Integer formatter | 152 | 152 |

These are individual functions. The per-kernel probe samples the calling
thread's stack distance at allocation and observer boundaries, excluding
the wrapper frame. A zero reading means no usable sample. Neither method
bounds an entire call tree, dynamic stack allocations or worker stacks.
The deep-chain test drops 20,000 linked tokens. No new unbounded stack
array was introduced. Blanket stack promotion of vectors or futures
would need proofs about growth, moves, pointer escape and suspension.

## Text and collections

* CSV treats separators as UTF-8 boundaries and copies contiguous fields
  in spans. After the first row the parser knows the expected width. A
  length guard avoids reserving that many slots for a short suffix.
  The writer sizes the quoted output with a counting pass before copying.
  This trades an extra scan for fewer growth requests. The exported table
  still owns each field. Empty fields, CRLF, embedded newlines and doubled
  quotes have distinct tests.
* Unescaped JSON strings borrow their bytes from the document's own
  source. Escapes require decoded storage. Typed arrays reuse a small
  scalar document up to 256 bytes, with a separate path for nested or
  larger values. Array serialization moves nodes into the final tree.
  Deferred depth and comma-inclusive size errors retain precedence
  relative to errors from later user serializers. CSV and JSON spare
  capacities can differ from dev.3. Callers should rely on the requested
  minimum capacity, not a particular growth sequence in these builders.
* HTTP validates borrowed line spans and the first colon before creating
  owned fields. Replacement consumes non-overlapping matches without
  creating a vector of slices. The empty pattern still visits scalar
  boundaries. Public values retain ownership.
* The heap sifts through disjoint slices. It reuses the input allocation
  for sorted output only when capacity equals length, preserving the
  previous exact output capacity. Otherwise the separate output remains.
  For 4,096 eight-byte items this eliminates 32,768 requested bytes
  when reuse is possible. AVL insertion relinks rotated children but
  stops propagating height changes as soon as a subtree stops growing.
  A new probe order and a different hash displacement computation were
  rejected after inconsistent time results.
* Up to 15 total input bytes bound the decimal mantissa below 10¹⁵.
  It and powers of ten through 10²² are exactly representable in binary64.
  A single multiply or divide rounds the signed value once. Extended
  evaluation, longer strings, invalid forms and unsupported exponents
  take the original checked C-locale path. Formatting a magnitude up to
  64 bits writes pairs of digits backwards into bounded local storage.
  The full 128-bit path remains available. No fast math is used.

## Interpreting the census

The timed link has no allocation wrappers. The separate RSS pass uses
a small wait4 parent, randomized order and identical call counts. RSS
includes resident code, loader and shared mappings. Tiny differences
are sensitive to address placement and the kernel's page accounting.
A smaller heap can coexist with unchanged or larger RSS.

The [untimed probe](../../benchmarks/v09/dev4/heap.c) wraps directly linked
malloc, calloc, realloc, posix_memalign and free operations. It serializes
updates to a fixed table. Each entry records the requested extent. A resize
replaces the previous extent and contributes its full request to cumulative
traffic. Peak live bytes count the maximum simultaneous client requests.
Peak usable bytes and maximum slack use glibc malloc_usable_size. They
exclude allocator headers and uncommitted virtual space. The table changes
scheduling, so the raw data include three fresh runs. Never compare the
probe's own process RSS with a production executable.

The `arena`, `retained_arena`, `mmap` and `non_top_free` columns report
mallinfo2 arena space, in-use arena bytes, mapped allocation bytes and
free bytes less the reported top chunk at return. These are process
observations. Thread caches, other arenas and runtime bookkeeping can
affect them. They do not prove leaks or quantify all fragmentation.
The `retained_live` field counts directly tracked requests still outstanding.
A resize that changes address contributes the smaller of old and new
requested extents to `moved_payload`. This is a logical preservation
requirement, since remapping can avoid physical copying. The separate
`copy_calls_bytes` column counts external memcpy and memmove argument
sizes. It excludes inlined copies, other libraries and allocator internals.
No physical DRAM traffic claim follows from those two counters.

An unmatched free flags a boundary the tracer cannot see. Those heap
comparisons are unavailable. Even with no such free, allocations
internal to SQLite, libc, dynamic libraries, thread stacks and mappings
can escape wrapping. The joint scoreboard also requires separately
measured RSS. All primary comparisons use the host's default allocator.
The [TCMalloc run](../../benchmarks/v09/results/linux-x64-dev4/sensitivity.json.gz)
is a separate timing diagnostic.

## Measurements

Portable, one invocation, dev.3 → dev.4. Requested bytes include replaced
allocations. RSS medians in KiB come from separate equal-work processes.
Most of these RSS differences fall inside the uncertainty intervals.

| Workload | Requests | Cumulative B | Peak live B | RSS KiB |
|---|---:|---:|---:|---:|
| 512 yields | 517 → 3 | 3,464 → 872 | 1,420 → 872 | 2,684 → 2,694 |
| 128 one-yield tasks | 902 → 260 | 41,072 → 28,752 | 32,920 → 28,752 | 2,688 → 2,676 |
| 512 child tokens | 1,038 → 520 | 87,808 → 63,368 | 83,824 → 63,368 | 2,818 → 2,812 |
| 64 pool submissions | 268 → 140 | 14,384 → 13,360 | 14,344 → 13,328 | 2,816 → 2,798 |
| Replacement, 1,024 | 35 → 23 | 104,419 → 38,899 | 52,224 → 19,456 | 2,464 → 2,504 |
| CSV, 128 | 1,052 → 595 | 38,361 → 21,819 | 20,992 → 16,920 | 2,488 → 2,506 |
| JSON, 128 | 536 → 291 | 61,759 → 48,155 | 24,217 → 16,813 | 2,498 → 2,450 |
| HTTP, 32 | 736 → 544 | 24,384 → 17,216 | 451 → 361 | 2,666 → 2,648 |

On native CSV at 128 rows the resize count fell from 537 to 80. The
preserved payload fell from 6,264 to 3,120 B and external copy arguments
from 2,624 to 1,728 B. Peak usable space fell from 30,376 to 25,352 B,
well above the 16,920 B requested peak. The sampled stack fell from 960
to 800 B. Peak live requests were 15,456 B for each C build and 20,128 B
for Rust. Native JSON used **more** resizes (17 → 27) despite lower peak
usable space (26,952 → 16,864 B). The three controls needed just 2,560 B
of traced live storage. At 512 yields, peak usable space fell from 1,456
to 888 B and sampled stack from 400 to 304 B. Each C build requested
96 B in one call, Rust 192 B in five.

### Repeated allocation and retention

The [response cache](../../benchmarks/v09/results/linux-x64-dev4/cache.json.gz)
at 8,192 updates requests 267,399,808 B from tep in 8,194 calls. A
65,536 B source and 1,024 vector headers account for 90,112 B. C uses
16-byte descriptors, saving 8,192 B. Rust and both tep versions charge
24 bytes per slot. Uniform replacement peaks at 34,882,891 requested
and 34,891,312 usable bytes for portable tep. The hot subset reduces the
requested peak to 22,416,754 B with the same cumulative traffic.

After one and 32 full uniform lifetimes, the instrumented glibc arena
still spanned 36,896,768 B. In-use arena bytes went from 70,544 to
75,504. The hot subset's arena grew from 16,838,656 to 22,487,040 B,
with 45,632 and 56,144 in use. Directly tracked live requests returned
to zero. Both tep versions showed these values. Forcing a trim or
switching the process allocator would affect unrelated allocations.
These results give no basis for making either a default.

Each run logically copies 267,309,696 B into new bodies. At the
[historical streaming rate](BOTTLENECKS.md) of 29.55 GB/s, reading and
writing that volume would take 18.1 ms. A reused 64 KiB source and hot
destinations can remain cached, so this model overstates required DRAM
traffic. At the illustrative 294.4 GB/s hot-data rate the copy alone
takes about 1.82 ms. Portable medians were 21.56 ms uniform and 11.20 ms
skewed. Allocation, eviction, page faults and dependency costs remain.
All 12 timing comparisons against dev.3 were unresolved.
