# Synchronization and parallel execution in 0.9.0-dev.6

[Workloads and reproduction](../../benchmarks/v09/dev6/sync/README.md) ·
[All measurements](../../benchmarks/v09/reports/linux-x64-dev6/SYNC.md) ·
[Asynchronous scheduling](ASYNC6.md) · [Thread and channel APIs](../systems/concurrency.md)

## Findings

The largest change is the cost of dispatching many small mutable slices.
Four workers processing 16,384 one-element slices took **24.45 µs** on
a warm pool, down from **3,239.28 µs**. Each worker still invokes the
callback for each claimed slice. The change removes almost all recursive
queue submissions. A full tep command including pool creation, 16 passes
over 8,192 elements and an order-sensitive checksum was **23.90×** faster
with a bootstrap interval of 17.97–27.00×. Static partitioning in C and
Rust had lower four-worker medians on the first layout.

### Final release comparison

The [final historical run](DEV6.md) contains 66 synchronization and
parallel timing rows. These cover thread creation, mutexes, rwlocks,
atomics, the bounded queue, ThreadPool, parallel sum with 1, 2 and 4
workers, and parallel sort, each at three sizes and two profiles.
Compared with dev.5, 36 improved and 30 were unresolved. Among those
36 were **all 24 parallel sum and sort cases**, including four
two-worker regressions in the earlier build. Compared with the fastest
of GCC, Clang and Rust, 6 improved, 42 were slower and 18 were
unresolved. All six wins against the controls were integer sorts.
These are timing results for the primary release layout. Memory,
layout sensitivity and replication have separate scoreboards.

Medians below are µs from 30 randomized rounds per row. The final
column divides the dev.5 median bounds by the opposite dev.6 bounds
from the [sign intervals](../../benchmarks/v09/harness/measure.py).
It gives a conservative speedup range on this host. Each workload
includes setup, work and teardown.

| Profile and operation | dev.5 | dev.6 | GCC | Clang | Rust | Speedup range |
|---|---:|---:|---:|---:|---:|---:|
| Portable, two-worker sum 131,072 | 159.03 | 125.71 | 124.00 | 121.72 | 120.91 | 1.214–1.333× |
| Portable, two-worker sum 262,144 | 283.77 | 225.11 | 224.56 | 206.27 | 210.78 | 1.212–1.289× |
| Native, two-worker sum 131,072 | 177.85 | 145.91 | 119.69 | 133.54 | 141.75 | 1.158–1.268× |
| Native, two-worker sum 262,144 | 325.28 | 272.88 | 216.67 | 249.41 | 260.42 | 1.127–1.254× |
| Native, two-worker sort 8,192 | 281.80 | 35.37 | 147.93 | 136.67 | 80.28 | 7.651–8.368× |
| Native, two threads, 16,384 adds each | 812.18 | 394.87 | 568.77 | 528.54 | 396.73 | 1.492–2.702× |
| Native, pool of two, 256 squares | 236.30 | 170.05 | 17.17 | 17.21 | 19.17 | 1.224–1.573× |
| Native, capacity 64, 2,048 messages | 538.72 | 531.48 | 388.97 | 387.35 | 106.91 | 0.709–1.568× |
| Native, spawn and join eight threads | 95.23 | 102.24 | 92.16 | 89.67 | 110.21 | 0.684–1.378× |

The native two-thread atomic result is unresolved against Rust. At
262,144 squares with two workers, the final release remained slower
than GCC. At that size, native one- and four-worker medians were
314.62 and 265.23 µs in tep. The small four-worker advantage over two
illustrates the effect of shared serial work and pool construction
in a complete invocation.

### First historical run, before direct callback lowering

The following are measured medians in µs on the Intel i5-13420H, Linux
x86-64, CPU-native profile of the [first dev.6 matrix](../../benchmarks/v09/results/linux-x64-dev6/before-callbacks/).
The two-worker regression in that build prompted the last compiler
change described below. Use the final matrix for the release results.
Comparisons include all workload-specific construction, synchronization and destruction. The
last column shows cumulative allocation requests in bytes for tep.
The [release scoreboards](DEV6.md) apply the timing, heap and RSS
decision rules. A lower median alone cannot establish a win.

| Operation | dev.5 | dev.6 | GCC | Clang | Rust | Requested B before → after |
|---|---:|---:|---:|---:|---:|---:|
| Two threads, 16,384 adds each | 689.95 | 353.17 | 549.16 | 504.71 | 362.73 | 1,880 → 1,880 |
| Fresh two-worker pool, sort 8,192 integers | 279.10 | 34.43 | 145.81 | 134.31 | 79.01 | 132,000 → 65,968 |
| Two workers, 256 squares | 224.91 | 169.58 | 17.16 | 16.84 | 18.30 | 47,152 → 26,672 |
| Capacity 64, 2,048 messages | 479.44 | 422.55 | 391.10 | 400.49 | 92.51 | 2,648 → 2,616 |
| Spawn and join eight OS threads | 100.30 | 100.64 | 90.73 | 90.37 | 107.56 | 3,840 → 3,776 |
| Two workers, sum 262,144 squares | 328.76 | 372.93 | 209.73 | 249.00 | 253.73 | 2,098,144 → 2,097,648 |

The archived dev.5 two-thread result of 805.967 µs and the fresh dev.5
result above were obtained at different times. The latter supplies the
comparison. The [tep](../../benchmarks/v09/tep/systems.tep),
[C](../../benchmarks/v09/c/systems.c) and
[Rust](../../benchmarks/v09/rust/systems.rs) cases do the same two
sequences of AcqRel increments and one Acquire read. C uses a stack
counter, Rust and tep share ownership. For other rows the work contracts
differ more substantially.

* The C and Rust square jobs live in an array with a shared atomic cursor
  and fixed result positions. tep creates independently joinable,
  droppable results behind an open FIFO. Batching across public calls
  would delay visible work and change shutdown and drop behavior.
* The C channel is a fixed pthread ring without endpoint lifetimes.
  Rust uses a bounded MPSC queue. Both run the SPSC trace. The new
  topology study uses Crossbeam's MPMC channel for a stronger Rust
  comparator and checks the same payload arithmetic in all adapters.
* C sorts two halves with qsort, Rust uses stable slice sorts and both
  merge into another array. All compute the same positional checksum.
  The historical key range has 1,009 values. The new wide integer
  workload tests the fallback as well.

## What changed and why

[Development probes](../../benchmarks/v09/dev6/sync/pilots.json.gz)
interleaved the preceding candidate and the reference before freezing
the product. The following medians in µs describe those experiments.
Intermediate builds and background load changed during development.
Use the release matrix to compare versions.

| Native 4N experiment | dev.5 | Previous | Candidate | Principal observation |
|---|---:|---:|---:|---|
| Inline ordered fetch and project Arc payload | 794.76 | 794.76 | 472.31 | Ordering dispatch and header reads leave the loop |
| Reuse the integer sorter for par.sort | 424.96 | 378.63 | 42.18 | No comparator dispatch or full-size merge buffer |
| Replace the per-job condition pair | 227.94 | 263.00 | 188.46 | Synchronization moves to a blocking join |
| Pack the ring and limit wakeups | 483.22 | 464.77 | 397.75 | A buffered item offers at most one needed wake |
| Inline initial deque storage, sort workload | 299.73 | 37.30 | 36.26 | Four fewer pool allocations, timing change small |

### Ordered operations and ownership

The minimum work for the atomic test is 32,768 independently observable
RMW operations and publication to a joining thread. Combining increments
or keeping a private sum would change both intermediate visibility and
the order of the atomic modifications. The dev.5 loop used two out-of-line
calls per addition. Eliminating those calls was the highest-confidence
change. Padding the Arc would add storage without separating the two
writers. A new biased reference scheme would affect weak upgrades and
unrelated readers while leaving the contended payload unchanged.

On optimized 64-bit targets the LLVM emitter computes the Arc payload
address from its declared type. The C build asserts a 40-byte, 8-aligned
header, and the LLVM struct field offset rounds up to the same payload
alignment as allocation. A valid strong reference keeps that allocation
alive. Counts, weak exclusion, destruction and upgrade rules are unchanged.
Null and unsupported paths retain the runtime checks.

The integer fetch operations select LLVM `atomicrmw` with monotonic,
acquire, release, acq_rel or seq_cst ordering, using signed or unsigned
min/max as appropriate. Each RMW linearizes at the atomic modification
and returns the prior value. Invalid orders still reach the C diagnostic.
Compiler and hardware fences, loads, stores and compare-exchange use the
existing ABI. Debug and 32-bit code keep the C implementation.

In the first native systems run the two atomic loops contained
`lock add [base+0x28],reg`. The previous code called
`tep_rt_arc_data` and `tep_rt_atomic_usize_fetch_add`. Calling-thread
instructions per invocation fell from 494,402 to 117,494. Elapsed time
per required addition, including lifetime costs, fell from 21.06 to
10.78 ns. Shared cache-line ownership, checked arithmetic and OS thread
startup remain. This effective cost on this host provides no hardware
latency guarantee.

The mutex and rwlock guards can outlive their owner and a condition
wait releases the lock temporarily. Removing their independent lifetime
references would require a separate escape proof. In the first native
run the 4,096-pair rwlock case still executed 958,925 driver instructions
compared with Rust's 176,267. In the final run two contending mutex
users took 674.90 µs compared with Rust's 319.19 µs. Blocking paths
retain the OS waits, predicate loops and barrier generations. No
adaptive spin policy was introduced.

Semaphore acquire already owns the mutex when decrementing the count.
It now retains the permit's reference there. A combined permit drop
returns a unit and releases the reference under the same mutex. Overflow
checks precede the transitions. The last releaser destroys after unlock,
so a permit can outlive the owner. A waiter registers before releasing
the mutex to wait, rechecks availability after reacquisition and leaves
the waiter count under that mutex. A release with waiters signals one
for a single unit and broadcasts for multiple units. This removes two
locked reference operations per pair and adds one word to the semaphore.
The owner drop now takes the mutex. The separate release and drop
functions remain available. The nine-pair study measured 67.48 → 56.49
ns per acquire and return in a previously multithreaded process. Its
paired ratio interval of 0.99–1.47 includes parity.

ConcurrentMap insert records the first empty slot under the write guard
and uses that probe when no resize is needed. Growth still recomputes
the index. Existing keys replace the value and return the previous one.
This saves a second probe on eligible inserts. The 65,536-key insert
and lookup command measured 1.02× with interval 0.99–1.08, unresolved.
Sharding would also need a contract for global iteration and size.

### Thread lifetime, publication and reclamation

An owned or scoped OS thread can store a word-sized, naturally aligned
capture and a short result in its existing handle and tail. The entry
consumes the captures only after successful creation. On failure the
caller retains them. Larger and over-aligned values use the existing
allocation path. A small scoped return can occupy its tail until scope
exit. The eight-thread trace now makes 33 allocation requests versus 49.
Thread creation dominates the end-to-end time.

The persistent ThreadPool still serializes admission and dequeue under
the FIFO mutex. A shutdown check before allocation preserves the closed
error. A second check under the mutex orders enqueue against shutdown.
Workers retire one task and dequeue the next in one critical section.
Shutdown drains accepted work and joins workers. Completed result handles
can outlive the pool.

The original task header cost 144 bytes, including a mutex and condition
variable per task. A single atomic state replaces those fields because
a handle has exactly one consumer. A slab would retain high-water memory.
Borrowing a shared pool condition would tie handles to pool lifetime.
Spinning on completion would consume a core when tasks block. The new
header costs 64 bytes. A blocked join uses a 96-byte stack waiter.
Clang's native static join frame grew from 40 to 136 bytes. This cost
is paid per active stack frame and does not grow with queued jobs.

1. The worker writes the result and exchanges the state for a finished
   sentinel with acquire-release ordering. After publishing, it may
   touch the task only if it saw an earlier dropped sentinel.
2. A join seeing finished through an acquire load consumes the result.
   Otherwise it initializes a private waiter and installs its address
   by acquire-release compare-exchange from null. Failure acquires the
   already-published result. No second handle owner can compete.
3. If the worker saw a waiter, it sets the predicate and signals while
   holding the waiter's mutex. The joiner checks the predicate under
   the same mutex, including after spurious wakes. Reacquisition after
   the worker unlocks publishes the result and ends the worker's access
   to the waiter's stack storage.
4. Drop exchanges the state for dropped with acquire-release ordering.
   If completion came first, drop destroys the result and task. Otherwise
   the worker sees the dropped sentinel and owns destruction. Exactly
   one side frees the task. A successful join moves the result to its caller.

[The persistent study](../../benchmarks/v09/dev6/sync/storage.json)
ran nine paired processes per version. A two-worker pool completing
1,048,576 squares took 631.50 → 423.83 ms, or 1.66 → 2.47 million
tasks/s. The median paired speedup was 1.47× with a 96.09% sign
interval of 1.43–1.55. Voluntary switches fell from 306,167 to
243,267. After settling, a 100 ms idle period consumed 27.25 → 23.27
µs of process CPU, an inconclusive timing difference.

| Linux glibc snapshot | dev.5 B | dev.6 B |
|---|---:|---:|
| Handle array before pool creation | 8,208 | 8,208 |
| Empty pool | 11,072 | 11,072 |
| Largest of three sampled batches before join | 181,536 | 99,616 |
| After first, middle and final joins, median at each point | 20,256 | 18,976 |
| After shutdown and pool destruction | 18,272 | 16,992 |

The 81,920-byte difference in a batch equals 1,024 × 80 bytes. The
samples include allocator caches. The post-shutdown footprint exceeds
the starting point even though the sanitizer found no leak. Both pool
types retain the configured 8 MiB virtual stack reservation per worker
on this host. Resident pages and stack high-water usage are different
quantities.

### Buffered and rendezvous channels

A fixed ring now shares an allocation with its header where alignment
allows. The header shrank from 304 to 272 bytes on this host. Capacity
64 with 8-byte messages costs 784 requested bytes and one allocation.
A capacity-63 ring with 512-byte messages costs 32,528 bytes. Ordinary
one-shot payloads share their 144-byte header allocation. Over-aligned
payloads retain separate storage. Buffered and rendezvous waiter fields
share a union because channel kind is immutable. Ring increments now
wrap by comparison at any capacity. A word move uses fixed-size memcpy,
preserving unaligned and alias-safe transfers. The growable queue still
allocates on growth. Empty fixed rings avoid eagerly clearing all slots.

A successful send copies into an unoccupied slot before incrementing
length under the mutex. A receive removes the oldest occupied slot
before releasing that mutex. These transitions linearize the operations
and the mutex publishes the payload. On error the sender retains
ownership. Final destruction walks the still-occupied slots in FIFO
order. Select registrations retain storage independently of endpoint
connectivity. Final disconnect broadcasts and select notifications
remain separate. Capacity zero still matches queued rendezvous waiters
under the mutex and commits the transfer directly.

The count of waiting receivers includes threads signalled but yet to
reacquire the mutex. While any receiver is asleep, available items
cannot exceed the number of signalled receivers. At an empty queue a
new sleeper can register. Adding a unit signals when the resulting
length is at most the registered count. If that check fails, all
registered receivers already have a wake. Removing a unit decreases
availability and a barging receiver can only reduce the need for
another wake. A woken receiver either consumes an item under the mutex
or observes that it must wait again, time out or disconnect. The
argument mirrors for available spaces and waiting senders. The deadline
and disconnect checks still run under the original lock. This is a
lost-wakeup argument, with no new FIFO guarantee for OS waiters.

The 32,768-message SPSC diagnostic counted 65,538 mutex calls in each
version, with 5,244 → 560 signal calls. A single-slot ring still issued
2,046 signals for 1,024 transfers. The 512-byte SPSC case took 3,520.66
→ 2,166.80 µs in the first layout. The paired ratio was 1.63×
[1.44, 1.93]. Small SPSC timing was unresolved at 1.07× [0.85, 1.57].
The fully contended four-by-four queue took 9,745.20 µs against
Crossbeam's 1,694.07 µs. The skewed case took 12,474.37 µs against
981.66 µs. Serialization and parking still dominate the gap.

[Failed nonblocking operations](../../benchmarks/v09/dev6/sync/availability.json)
isolate the empty and full paths from transfer costs. On an empty,
connected ring the median try-receive took 14.35 → 14.33 ns. A full
ring returned the caller's unsent word in 14.64 → 14.71 ns. Both
paired intervals include 1. GCC and Clang measured 13.81–14.10 ns
across the two operations, and Rust took 6.70–6.71 ns. These attempts
take the mutex and return before the payload copy or wakeup path.
Neither copy nor wakeup changes address that uncontended lock cost.

A single handle count cannot prove one concurrent caller because an
endpoint can be shared. Specializing to a single-writer ring from the
handle count would allow races. A sequence-number MPMC ring needs a
publication protocol for reservations, timeouts, disconnection, select
and destructor ownership. Holding back a batch of sends past successful
returns would also change visibility and backpressure. These designs
remain candidates for a separately verified implementation.

### Work stealing and reductions

For K application chunks, let W be the smaller of K and the configured
pool size. The old recursive split exposed K−1 separate fork-joins.
A static cut per worker would minimize scheduling overhead for regular
inputs while assigning all expensive slices in one region to the same
worker. A shared cursor per element would avoid those joins at the price
of K contended atomic operations. The chosen runner tree creates W−1
fork-joins and claims contiguous batches of ceil(K / (32W)) chunks.
The number of successful ticket increments is at most 32W, plus W end
checks. The factor 32 is a load-balancing heuristic. Empty input returns
immediately and a one-worker pool loops directly.

For K = 16,384 and W = 4 this replaces 16,383 forks with 3 and at most
132 ticket increments. The minimum work includes 16,384 callback
invocations and each input's read and write. A diagnostic process with
one cold and four warm dispatches measured the following medians over
five trials. The lock and hardware counts come from separate binaries.

| Whole-process work | dev.5 | dev.6 |
|---|---:|---:|
| Direct pthread mutex acquisitions | 252,519 | 113 |
| Condition broadcasts | 81,917 | 11 |
| Retired user instructions, including workers | 37,590,632 | 2,356,427 |
| User cycles, including workers | 109,952,668 | 1,732,029 |
| Branch misses | 146,663 | 2,185 |

More than 93% of the previous instruction budget disappeared on this
input. Reprofiling found Rust's static partition at 2,328,974
instructions but only 953,714 cycles. With so little arithmetic, the
remaining shared tickets, startup and parking matter. The four-worker
cold dispatch took 79.89 µs and teardown took 22.39 µs. A single warm
call took 24.45 µs. At 262,144 elements with 16 arithmetic rounds
dev.5 and dev.6 retired 112.53 and 112.47 million instructions. There
is little scheduling work to remove on that shape. The first-layout
paired speedups at 4,096, 8,192 and 16,384 one-element callbacks were
49.27×, 66.60× and 127.65×. The independent layout at 16,384 gave
101.78×. Neither these ratios nor the common callback measure complete
application speedup.

Each worker deque initially uses two inline slots. The old 72-byte
header and 256-byte ring became 96 bytes total. Growth copies live
pointers under its mutex, retaining the injector fallback on allocation
failure. The stable deque array supplies worker startup arguments and
outlives worker joins. In the allocation census, a four-worker pool
processing 16,384 elements peaked at 131,712 requested bytes including
the 131,072-byte input. Its residual tracked heap was zero after drop.

* Queue publication and claim take the corresponding mutex. The queue
  count increments before publication unlock. An early empty check
  skips a futile traversal. Before sleeping, the worker registers and
  rechecks work under the pool mutex with the existing sequentially
  consistent counter protocol. The early check cannot authorize sleep.
* A relaxed fetch-add only assigns a unique batch. For a successful
  ticket, its starting index is smaller than K. Length is bounded by
  subtraction before adding the final offset. Queue publication makes
  the context visible. The worker's release store to done and the
  joiner's acquire load publish all result writes. Broadcast suppression
  checks the registered waiters while holding the predicate mutex.
* Children use disjoint slices and the original result index. Joiners
  can help with other work while waiting, including nested parallel
  operations. Dispatch creates no second worker pool. Cancellation
  checks for short-circuit operations and the original final fold
  remain in the compiler-generated callback and combining code.
  Reordering ticket assignment cannot reorder a deterministic merge.

The investigation also found a pre-existing bounds error. With four
workers, 17 values and 16 nominal slots, a rounded grain of two made
slot nine start at 18. Unsigned subtraction then produced a huge
remainder. A dev.5 count returned 31. Mapping or summing could read
past the slice. The compiler now caps the count at the smaller of the
nominal count and floor(length / grain) + 1 for positive input.
This retains existing valid boundaries, including an empty final
slice when its start exactly equals length. The 17-value count is 17.
No floating-point reassociation or change to user-specified chunk size
is needed.

### Strong scaling, weak scaling and crossover

Times below are warm medians in µs from the shared 64-bit transform.
The one-worker run is the sequential version of that callback. The
first four CPUs are distinct performance cores. The all-CPU run adds
four efficiency cores and four hardware siblings. These data describe
one machine under the measured load and affinity.

| Elements or mode | 1 | 2 | 4 | 12 |
|---|---:|---:|---:|---:|
| Compute 256 | 2.62 | 3.61 | 8.36 | 115.93 |
| Compute 4,096 | 26.11 | 17.04 | 18.06 | 142.12 |
| Compute 16,384 | 100.54 | 56.38 | 36.89 | 106.56 |
| Compute 65,536 | 409.01 | 211.83 | 117.51 | 129.48 |
| Compute 262,144 | 1,549.58 | 819.05 | 484.34 | 695.21 |
| Weak, 32,768 per worker | 212.03 | 206.53 | 218.29 | 1,318.98 |
| Streaming 4,194,304 | 3,121.23 | 2,166.65 | 1,905.66 | 2,317.50 |

The first sampled two- and four-worker crossover was 4,096, placing
the observed crossover between 256 and 4,096 for this compute body.
Twelve first passed one worker at 65,536. Four workers were faster than
twelve at every sampled compute size. At 65,536, strong efficiency
T₁ / (P × Tₚ) was 97%, 87% and 26% for P = 2, 4 and 12. With fixed
work per worker, weak efficiency T₁ / Tₚ was 103%, 97% and 16%.
Ratios above 100% can reflect clock, scheduling and cache variation.
These data do not justify a universal serial cutoff for arbitrary user
callbacks.

Streaming moves 67,108,864 logical bytes per pass. The measured rates
were 21.50, 30.97, 35.22 and 28.96 GB/s. The best of these gives a
1.91 ms budget for this traffic. It is an empirical plateau with the
shared kernel and this machine's cache hierarchy. Actual memory bus
traffic is unavailable. Twelve threads add no streaming throughput.
The [full ledger](../../benchmarks/v09/reports/linux-x64-dev6/SYNC.md)
includes CPU utilization, efficiency, heap ranges, RSS and context
switches. Across all 44 new rows, 10 had replicated timing gains over
dev.5 and 34 remained unresolved. Of the 24 multiworker comparisons
with a serial reference, 5 had a replicated scaling improvement and
19 were unresolved. No row established a replicated timing victory
over all three controls.

The separate [resource scoreboards](../../benchmarks/v09/reports/linux-x64-dev6/SYNC.md#replicated-timing-and-resource-scoreboards)
show lower peak requested heap than dev.5 in 43 of 44 rows, with one
unresolved. All ten replicated timing gains also used less live heap.
Five of these had lower high-water RSS on both layouts, satisfying
the strict simultaneous test. All five used one-element chunks with
multiple workers. The strict test recorded 44 losses against the
controls as a group. The pthread implementations keep the ring header
or thread bookkeeping on the stack and allocate no growable worker
queues. The heap test excludes stack and shared-library internals, so
lower requested heap alone cannot establish lower total memory use.

### Investigating two-worker sum regressions

In the first historical run, both 131,072 and 262,144 elements regressed
for portable and native two-worker sums. Unlike the new scaling study,
the historical driver permits four physical cores for every systems
kernel. All four regressions remain in that record.

[Participation tracing](../../benchmarks/v09/dev6/sync/participation.json.gz)
instrumented a separate binary and counted 36 invocations per size and
profile. On four CPUs every observed dev.5 call used three computing
lanes, two workers plus the installing thread. Every dev.6 call used two.
At 262,144 elements one extra caller chunk has 32,768 elements. The
observed increase of roughly 391,000 caller instructions matches one
additional twelve-instruction inner loop per element of that chunk.
The C and Rust versions spawn P computing threads and the caller joins.
The pool API still creates P workers. It does not promise that every
worker runs each callback.

We retested uninstrumented binaries in 21 randomized pairs with four
repetitions per trial. Intervals below are the sixth and sixteenth
ordered paired ratios, giving 97.34% pointwise sign coverage.

| Profile and N | Four CPUs, dev.5 → dev.6 µs | Ratio interval | Two CPUs, dev.5 → dev.6 µs | Ratio interval |
|---|---:|---:|---:|---:|
| Portable 131,072 | 160.36 → 172.28 | 0.836–0.953 | 173.62 → 171.71 | 0.995–1.028 |
| Portable 262,144 | 288.25 → 330.38 | 0.848–0.931 | 327.35 → 321.33 | 0.991–1.126 |
| Native 131,072 | 176.51 → 188.53 | 0.910–0.948 | 193.59 → 206.96 | 0.917–1.080 |
| Native 262,144 | 327.59 → 365.91 | 0.870–0.900 | 362.51 → 367.05 | 0.965–1.029 |

The differences were unresolved with two CPUs. Keeping a bounded runner
count avoids relying on an extra computing lane. The earlier native inner
loop still contained an indirect call for the stateless map function.
We addressed that cost in the final compiler and retained the lane limit.

### Direct callback lowering

The [parallel checker](../../compiler/tep_compiler/src/check/parallel.rs)
can see whether an inline callback has captures. Previously, a literal
with no captures decayed to a function pointer before building the
parallel context. The scalar projection then loaded that pointer and
called through it for **every element**. A test of 262,144 elements
therefore had 262,144 indirect calls, even though every call had the
same destination.

The last compiler change keeps the known symbol in the existing typed
closure representation. The environment contains an empty tuple with
zero payload bytes. The existing closure invocation code appends zero
capture arguments, then passes the same input arguments and result
type. The lifted symbol, region checks, checked arithmetic, capability
checks and Sync constraints remain in effect. Building, copying or
dropping the empty field tuple has no observable effect. Ordinary
function pointer expressions, including runtime-selected map functions,
keep their dynamic target. Literals with captures keep their original
borrow, move and destruction behavior.

This removes the need to propagate constants through the runtime queue.
It also avoids a speculative fast path comparing addresses inside
every iteration. Combining integer operations into vector instructions
would need to preserve the original checked overflow path. The direct
call enables ordinary inlining while retaining the arithmetic checks.

In the [isolated trial](../../benchmarks/v09/dev6/sync/callback-trial.json.gz),
each invocation ran the actual systems benchmark four times. All six
builds ran in randomized order across 15 rounds on the same four-core
allowance. The candidate kept the two-participant cap. Times below
are µs per two-worker sum, with the paired 96.48% interval for the
earlier dev.6 build divided by the direct-call candidate.

| Profile and N | dev.5 | Earlier dev.6 | Direct callback | GCC | Clang | Rust | Incremental interval |
|---|---:|---:|---:|---:|---:|---:|---:|
| Portable 131,072 | 157.20 | 178.65 | 130.57 | 124.68 | 119.60 | 120.12 | 1.31–1.46× |
| Portable 262,144 | 296.45 | 328.49 | 237.98 | 236.80 | 231.95 | 228.62 | 1.24–1.42× |
| Native 131,072 | 179.84 | 198.84 | 150.54 | 122.88 | 138.96 | 142.83 | 1.26–1.38× |
| Native 262,144 | 344.69 | 382.24 | 276.32 | 213.79 | 245.20 | 250.55 | 1.22–1.41× |

At native 262,144, median caller instructions fell from 3,609,345 to
3,085,020, a reduction of 524,325. The caller now executes inlined
checked multiplication and addition. The remaining gap includes input
construction, checked arithmetic, the temporary accumulator array and
pool lifetime costs. This pilot identified the remedy. The complete
release matrix supplies independent evaluation. In both profiles the
isolated compiler emitted exactly the same systems LLVM IR as the
release compiler. The sole byte differences in the corresponding
executables were the input filenames in the ELF string table. The
[audit notes](../../benchmarks/v09/dev6/sync/README.md) give the hashes.

### Adaptive integer sort

Comparison-based merging paid for a full auxiliary buffer, indirect
comparisons and task setup even when a sequential linear pass could
finish first. Parallel merge tuning would keep that scratch buffer.
Per-worker histograms would need a second reduction and extra storage
for every worker. Reusing the established adaptive integer sorter
removed a full N-element buffer and made keys with small range eligible
for a bounded histogram. An 8,192-element 64-bit input has 65,536
payload bytes. The earlier 132,000 cumulative requested bytes fell to
65,968. Native calling-thread instructions in the first run went from
2,296,352 to 237,306. The remaining end-to-end cost includes building
and dropping a user-requested two-worker pool even for a serial leaf.

Optimized `par.sort` selects the built-in 8-, 16-, 32- or 64-bit integer
order, including target-width integers. Equal primitive integers have
identical bits. There is no separately observable ordering of equal
records. Custom comparisons, records and `sort_by` retain the stable
merge implementation. The integer driver uses the existing signed-key
bias, dense and radix paths and introspective fallback. With enough
work and workers, it partitions around a median-of-three pivot.
A successful split puts all keys below the pivot to its left and all
others to its right. Disjoint children can sort concurrently, and their
concatenation is ordered after join. A skew outside the central 75% or
fewer than 32,768 elements uses the serial sorter. Each successful
recursive split divides the worker budget. The grain of 16,384 is a
conservative heuristic. It has no claim to be a universal crossover.

The warmed CLI comparison includes complete process startup, input,
sorting, checksum and shutdown on every measured invocation. Dense
8,192-element sorts repeated 32 times measured 7.06 → 1.20 ms. Wide
65,536-element sorts repeated four times measured 12.07 → 3.26 ms.
The final-driver [CLI replay](../../benchmarks/v09/dev6/sync/ordinary-replay.json)
reproduced the direction at 6.92× and 3.60× respectively. The
one-element chunk command replay measured 17.58×. The map comparison
again remained unresolved. Both ordinary binaries, the hosted object
and both runtime probes were byte-identical across this compiler update.

## Safety and scope of verification

* [The language tests](../../tests/concurrency/dev6_sync.tep) exercise
  empty and irregular lengths, collection order, reductions, mutable
  slices, integer widths, custom descending comparison, all five RMW
  orders and map replacement and removal.
  [Parallel callbacks](../../tests/concurrency/par_callbacks.tep)
  cover filter, map, reduction, empty and unit inputs, dynamic function
  pointers and captured values. [IR checks](../../benchmarks/v09/dev6/sync/callbacks.py)
  require direct calls in both reduction stages, an indirect call for
  the function pointer and rejection of mutable and non-Sync captures.
* [The stress harness](../../tests/runtime/dev6_sync.c) ran 96 seeded
  schedules with 1–4 readers and writers over rendezvous, capacities
  1, 3, 64 and 257 and unbounded channels. It checks exact delivery,
  single-consumer per-producer FIFO, disconnect after waiter registration,
  timeout and failed-send ownership, slot alignment, wraparound, zero
  size, select lifetime, drop counts, early and late joins, scope cleanup
  and owner-before-permit drop. Failure injection covers over-aligned
  results, short scoped captures, rings, one-shots and parallel pool
  construction. A single-worker test forces local queue growth failure,
  injector recovery, wraparound, successful growth and subsequent
  removal from both ends of the queue.
* [Integer sort differential tests](../../tests/runtime/integer_sort.c)
  verified 9,528 cases against qsort with multiple signedness, width,
  distribution and size combinations. The [focused checker](../../benchmarks/v09/dev6/sync/check.sh)
  passed the C stress and sorting tests and seven language programs under
  ASan with leak detection and TSan. C also ran under UBSan. Clang
  applied sanitizer attributes to verified generated IR. C source
  undefined-behavior instrumentation cannot be applied retroactively
  to an already lowered language program.
* [The independent oracle](../../benchmarks/v09/dev6/sync/oracle.py)
  checked 128 whole-program inputs against the two tep versions, plus
  68 transfer and 33 dispatch cases against all five adapters.
* [Finite state exploration](../../benchmarks/v09/dev6/sync/model.py)
  checked 4,792 channel states for capacities 1–8 and up to four clients
  per side, plus 15 handle states. It treats lock-held transitions or
  atomic state exchanges as indivisible. It abstracts away weak memory,
  OS fairness, compiler motion and actual pthread internals.

The raw timing results are for native Linux x86-64. The model, interval
estimates and dynamic tests each cover a limited domain. They cannot
establish scheduler fairness under arbitrary blocking callbacks or
prove the absence of races on every target. The [release report](DEV6.md)
separates native, emulated and build-only verification.

Remaining priorities are an independently verified sequence-number
channel with explicit cancellation and reclamation, cheaper guard
retention with escape proofs, and compiler propagation of arithmetic
bounds through parallel transforms. Those changes need evidence on
mixed workloads, including negative and failure paths, before adoption.
