# Async execution in 0.9.0-dev.6

[Scheduling ledger](../../benchmarks/v09/reports/linux-x64-dev6/ASYNC.md) · [Reproduction](../../benchmarks/v09/dev6/async/README.md) · [Trials](../../benchmarks/v09/results/linux-x64-dev6/async.json.gz) · [Task latency](../../benchmarks/v09/results/linux-x64-dev6/async-fairness.json.gz)

## What the historical comparison measures

The historical portable spawn kernel creates an executor, submits 128 jobs,
suspends each once and joins every handle. The dev.5 report measured 62.101 µs.
The 1.004 µs Clang implementation builds one contiguous array of state
machines with a private FIFO. It has no independently owned handles,
external wakers, reactor, registration, cancellation or result publication.
The original Rust implementation has boxed futures and a mutex-backed
ready list. Its task poll and wake protocol is closer but still narrower
than an executor supporting blocking work and remote cancellation.

Likewise the C and Rust cancellation controls walk a borrowed parent
pointer when reading a flag. tep propagates a cancellation to independently
owned children and wakes registered waiters. Both checksums are meaningful.
Treating the whole time or memory gap as removable overhead would be misleading.

The [scheduler application](../../benchmarks/v09/dev6/async/scheduler.tep)
separates direct and spawning costs and adds bounded, uneven retry jobs.
All implementations return an order-sensitive weighted sum. Each retry
performs one to four work blocks before proceeding, yielding after each
block. Every thirteenth job performs eight times as many steps per block.
The comparison includes a fresh runtime per page and an amortized case
with several pages per runtime. The C workers publish the entire page in
one batch. The Rust comparison uses the locally cached Tokio 1.54.1.
The zero-worker setting means one event-loop thread. Positive values count
worker threads in addition to the submitter. tep also runs a reactor thread.

## Measurements

Twenty randomly ordered rounds produced the Linux x86-64 medians below.
Each time in µs includes setup, the stated number of jobs and shutdown.
The last two columns give requested peak live bytes from a separate
instrumented invocation. The [full ledger](../../benchmarks/v09/reports/linux-x64-dev6/ASYNC.md)
includes every result, paired intervals, the held-out seed and latency probes.
The paired intervals are diagnostics with 98.82% nominal coverage per comparison.
The supplemental scoreboard instead requires separated 99% median intervals.
That stricter test finds eleven current-thread wins against dev.5. All eight
worker-pool comparisons with dev.5 remain unresolved.

| Work on one event-loop thread | dev.5 µs | dev.6 µs | GCC µs | Clang µs | Tokio µs | dev.5 live B | dev.6 live B |
|---|---:|---:|---:|---:|---:|---:|---:|
| 32,768 immediately ready children | 325.94 | 133.26 | 130.57 | 113.21 | 130.83 | 1,472 | 1,152 |
| 32,768 directly yielding children | 591.35 | 230.84 | 129.67* | 112.36* | 2,402.92 | 1,496 | 1,152 |
| 128 one-yield jobs | 30.56 | 21.29 | 0.80 | 0.65 | 26.71 | 85,368 | 43,136 |
| 2,048 one-yield jobs | 457.23 | 307.48 | 13.96 | 11.42 | 411.81 | 1,344,888 | 672,896 |
| 512 retry jobs | 1,214.66 | 1,123.74 | 924.45 | 772.72 | 949.22 | 337,272 | 169,088 |
| Eight pages of 128 retry jobs | 2,409.81 | 2,226.05 | 1,802.00 | 1,505.72 | 1,852.26 | 85,368 | 43,136 |

\* No peer exists in the direct C test. The specialized C loop folds out
the yield, giving a lower comparison without the Pending transition. It is
excluded from that timing scoreboard. The one-yield jobs use the same
state machine as retry jobs, so they retain more local state than the
historical microkernel.

Both direct workloads now perform three allocations in total for the
runtime, root waiter and enclosing frame. The number was 32,771.
The directly ready case fell from 6.06 million retired instructions on the
driver to 1.15 million. The remaining time is 4.07 ns per child, near
Clang's 3.45 ns recurrence. The yielding version fell from 9.77 million
to 3.54 million instructions. It spends about 3 ns more per step than the
ready path for suspension, the scheduler turn and resumption. The paired
speedups were 2.445× and 2.559×. Held-out 40,009-child runs measured
2.456× and 2.580×. Tiny spawned jobs beat Tokio on this host, with
higher single-thread peak live storage. The C batch FIFO remains substantially
faster. All four held-out rows separated from dev.5 in the favorable direction.

The 512-job retry page still spends 1.60 ms on four workers compared with
0.61 ms for Tokio. Whole-process voluntary context-switch medians including
two warmups were 1,442.5 for tep and 59 for Tokio. A single worker needed
3.20 ms, two needed 1.59 ms, and twelve needed 4.57 ms. On this workload
the current-thread executor beats every tested tep worker count. Shared FIFO
and registration synchronization are plausible contributors. Remote queue
contention is a high-priority follow-up. For eight smaller pages on twelve
workers the paired dev.5 / dev.6 interval was [0.812, 1.172], unresolved
despite worse dev.6 sample medians. No multicore lead was established.
The [scaling table](../../benchmarks/v09/reports/linux-x64-dev6/ASYNC.md#scaling-for-a-fresh-page-of-512-retry-jobs)
puts the tradeoff in jobs per CPU second. The current-thread executor
finishes 402,885 compared with 84,252 on four workers. Tokio finishes
456,599 and 198,813 respectively. These rates include process setup,
warmups and shutdown.

The [CLI cross-check](../../benchmarks/v09/results/linux-x64-dev6/async-cli.txt)
used nine trials per executable and verified identical stdout. On a single
current-thread runtime, 1,048,576 one-yield jobs took 225.75 ms in dev.5 and
153.50 ms in dev.6. The median speedup was 1.47× with a 95% bootstrap
interval of [1.46, 1.50]. For 65,536 retry jobs the times were 155.44
and 144.38 ms, a speedup of 1.08× [1.07, 1.08].

The separate [instrumented progress probe](../../benchmarks/v09/results/linux-x64-dev6/async-fairness.json.gz)
recorded 20,480 task latencies per build at each worker count. On four
workers, median latency fell from 2,152 to 1,583 µs, p99 from 4,221 to
3,839 µs and p99.9 from 4,464 to 4,232 µs. The worst observed gap between
polls, including the wait for the first poll, grew from 822 to 1,389 µs.
Idle process CPU time was about 25 µs in 50 ms for both builds. In a
separate long run on the current thread, RSS after one batch of 2,048
tasks and after all 512 batches was 3,024 and 3,088 KiB for dev.5, and
2,900 and 2,964 KiB for dev.6. Neither run returned that last 64 KiB at
shutdown. These samples show observed progress and retention, without
establishing a latency bound.

The readiness probe used 1,536 **local Unix socketpairs** under the process
limit of 4,096 descriptors. Each round sent one byte to each registered endpoint.
The median event-dispatch time fell from 1,795.7 to 158.8 ns per ready
socket. The paired ratio was 11.346×. With writes, event dispatch,
readiness consumption and reads included, the time fell from 3,360.3
to 1,371.0 ns per socket, a paired 2.387× [2.146, 2.681]. A standalone
generation lookup fell from 1,583.2 to 4.2 ns. It is measured separately
and overlaps the lookup performed inside dispatch. The next limit is
outside dispatch, which now accounts for about 12% of the full time.
At 64 sockets the full-time ratio interval [0.980, 1.054] remains unresolved.
These probes do not establish TCP, TLS or wide-area latency improvements.

## How the implementation changed

### Futures and lifetime proofs

The [LLVM emitter](../../compiler/tep_llvm/src/emit/async_sm.rs) inspects
checked MIR after the ownership and Send checks. A future temporary must have
exactly one definition and one consuming await in the same block, separated
only by flag bookkeeping. Stored, forwarded, escaping, recursive and
drop-bearing children keep the usual pinned allocation. The first inline
case admits scalar leaf functions of at most 16 locals and two arguments.
Their only suspension points may be verified direct yield intrinsics. The
parent holds the child's typed frame at a stable address, resets it on each
loop iteration and calls its real poll function. No destructor is due for
these scalar children. A Pending result still suspends the parent. Other
children continue through the two-word future ABI and the original cleanup
switch.

Direct yield temporaries lose their handle slots and private drop checks.
At most 32 unnamed scalar temporaries whose addresses are never borrowed
and whose values do not cross a suspension can use poll-local storage.
LLVM can promote those small allocas. Arguments, projected await destinations,
borrowed values and across-await locals stay pinned. On x86-64 the historical
one-yield frame falls from 48 to 16 bytes. The public handle stays 16 bytes.

### Submission, wakeup and completion

- A task starts with three strong references for the handle, active list and
  initial FIFO entry. A worker that loses the polling bit and sets QUEUED
  transfers its queue reference directly and never touches the task after
  publishing it. A remote wake still acquires a new reference. Shutdown
  rejection consumes that reference. The queue mutex orders publication and
  removal. FIFO order, one queued entry per task and backpressure in the
  surrounding APIs are unchanged.
- The poll owner writes a self-yield flag in its borrowed context. A Pending
  return and the existing acquire/release state transition combine the flag
  with any concurrent notifications. The queue still receives the task at
  its tail. Escaping wakers refer to the retained owner, never the stack
  context. The 64-bit context grows from 16 to 24 stack bytes.
- A current-thread Runtime is neither Send nor Sync. Its owner alone modifies
  the active list. External cancels and wakes still use atomic state and
  the synchronized queue. The multithreaded registry keeps its mutex.
  A TLS identity check suppresses a current-thread reactor signal only when
  the driver is already running the submitting thread. Remote publication,
  the recheck before parking and the dedicated multithreaded reactor retain
  their wake protocol.
- A unique join future owns the only result consumer. The poll owner drops
  the frame without a lock, then publishes DONE or cancellation and CLEANED
  with an acquire/release compare-exchange. Only an acquire observation of
  DONE permits result access. Completion exchanges the join waker with null,
  even for an empty slot. If registration's exchange wins, completion takes
  and wakes its waker. Otherwise the exchange acquires completion's published
  state and the recheck observes it. Dropping an abandoned join unregisters
  any remaining waker. The exchange transfers exactly one reference.
- Finish releases its worker and active-list references together. Shutdown
  already detached its active entry and releases only that one reference.
  Final destruction checks for an unconsumed result. The per-task mutex is
  gone. On Linux x86-64 the control block falls from 152 to 112 bytes before
  result storage. The runtime remains 584 bytes and the root waiter 128 bytes.

An existing starvation case was reproducible. A continuously self-waking
root bypassed timers and readiness checks indefinitely. In the new
[progress test](../../tests/concurrency/async_frames.tep) a child arms a
timer, the root waits beyond its deadline, then yields 256 times. The dev.5
binary failed the completion assertion. The current-thread driver now
services registered timers and descriptors without parking after at most
64 consecutive root turns. A runtime that never registered either source
skips the clock and reactor work. This is a cooperative turn bound. A
single long poll can still delay progress.

### Cancellation

A leaf token needs 40 bytes. The first child or waiter publishes an 80-byte
registry with an acquire/release compare-exchange. A racing cancellation
can instead install a terminal sentinel. Both outcomes are permanent.
A losing allocator destroys its unpublished mutex and releases the storage.
If there is a registry, its mutex serializes insertion, removal and
cancellation. Waiters are detached under that lock and woken outside it.
Creating a child after cancellation gives it a terminal sentinel.

A linked child retains its parent. Final release either takes the parent's
registry mutex or observes the prior detach through the strong-reference
release sequence. Parent cancellation can clear a child's parent link only
after acquiring a nonzero reference under the mutex. Failed retains leave
the parent reference to the final releaser. Successful detaches release
their parent references together while the canceller holds its own. The
existing iterative walk still bounds stack consumption on deep trees.

This favors broad trees. A chain in which almost every node has a child
uses 120 bytes and two allocations per internal node versus the earlier
112 bytes and one allocation. A token with active waiters has the same
trade-off. Waiter fan-out beyond the small temporary waker array can still
allocate during cancellation.

### Readiness dispatch

The old reactor looked through every descriptor bucket to match **each**
kernel token. An all-ready burst could therefore require quadratic work.
The additional token chain fits into the same 56-byte registration after
reordering fields. The two indexes share one allocation, initially 32 buckets
each, totaling the previous 512 bytes. A resize doubles both tables when
the mean chain length reaches four. Growth failure leaves both previous
indexes usable. An expanded table is freed on removal of the last entry.
A partially drained table can retain its high-water capacity while at least
one descriptor remains registered.

The I/O mutex protects both links, insertion, rehash, token lookup and
deregistration. Full-width monotonically assigned generation tokens continue
to distinguish delayed events after fd reuse. A deleted registration cannot
be found by a stale event. Waker slots take references only when actually
published. The expected lookup cost is constant with distributed keys.
Deliberately colliding descriptor hashes can still make one chain linear.
The index applies to Linux epoll and Darwin kqueue. Windows continues to
use its completion-port path. The socketpair measurements are native Linux.

## Optimization record

Initial accounting covered 128 × (152 control + 8 result + 48 frame + 8
handle) = 27,648 of 28,752 requested bytes in the one-yield pilot. The
cancellation tokens consumed 2,049 × 112 = 229,488 of 247,688 bytes.
Two polls per yielding task imply at least 256 poll transitions per 128
jobs. The specialized C implementation gives a useful lower comparison
for the cooperative part. One batch of 1,536 ready descriptors requires
at least 24 kernel event batches at the existing limit of 64. No table
scan is required by the protocol.

Ranked hypotheses were to transfer ownership and replace per-task locking
(15–35% less time, 40 bytes saved), move cancellation lists to first use
(60% fewer requested bytes on broad trees), embed small direct children
(zero per-child allocation), coalesce poll-local notifications (10% less
yield time), and test the case for more scheduling queues. The first
change alone reduced instruction count more than time. Reference transfers
and the remaining queue path were the next costs.

The [development pilots](../../benchmarks/v09/results/linux-x64-dev6/async-steps.jsonl.gz)
used nine randomized local trials. These short, sometimes load-sensitive
pilots guide development. The separately collected release studies support
comparative conclusions. The following before and after columns are paired
medians within each development step, in µs.

| Change | Work | Previous | Candidate | Interpretation |
|---|---|---:|---:|---|
| Atomic join publication | 512 spawn/yield | 114.51 | 109.70 | 1.175 M → 0.975 M instructions, mutex removed |
| Queue reference transfer | 512 spawn/yield | 110.61 | 97.49 | Fewer locked reference updates |
| Lazy token registry | 2,048 children | 271.93 | 198.16 | 247,688 → 100,240 requested bytes in this pilot |
| Frame storage | 2,048 root yields | 20.17 | 17.11 | 872 → 768 requested bytes |
| Poll-local yield and local signaling | 2,048 root yields | 17.06 | 10.70 | Retained the Pending boundary |
| Active-list ownership and final release | 512 spawn/yield | 84.51 | 77.08 | 918,057 → 853,547 instructions |
| Progress checks | 2,048 root yields | 10.22 | 11.49 | Accepted to prevent starvation |
| Skip unused readiness sources | 2,048 root yields | 17.56 | 16.78 | 160,634 → 153,434 instructions under variable load |

The [IR and assembly inventory](../../benchmarks/v09/results/linux-x64-dev6/async-ir.json.gz)
covers the generated application polls and available optimized async runtime
functions. On x86-64, the yield helper becomes a byte store and return on a
valid context. The task completion sequence retains a locked compare-exchange
and an exchange of the join slot. The application page has 570 static
instructions versus 636 before, and its worker has 153 versus 219. The
cancellation routine grows from 234 to 254 instructions because it has
separate leaf and registry paths. Static counts include cold paths.

## Verification and remaining constraints

The scheduler checks 88 seeded and edge cases per implementation. The
[IR regressions](../../tools/tep/tests/async_storage.rs) cover immediate,
stored, owned and yielding paths. The [race harness](../../tests/runtime/async_races.c)
exercised 16,448 task lifecycles and 256 concurrent registrations, including
waiter registration versus cancellation, duplicate self and remote wakes,
abandoned joins, repeated cancellation and shutdown, and allocation failure
during index growth. Native ASan, UBSan, leak checks and TSan passed.
The [small models](../../benchmarks/v09/dev6/async/model.py) enumerate
32 join paths, 60 pending transitions and 90 registry orders. They model
linearization points and selected stale reads. They cannot prove the whole
runtime race-free or cover weak-memory compiler transformations.

The shared FIFO still serializes remote submissions. No work-stealing
implementation, busy-spin interval, timer-wheel replacement or speculative
direct handoff was shipped. The single-owner, shared-queue and remote
notification cases have different synchronization requirements. A local
queue would need a fair merge with older remote work and a tested shutdown
protocol. A timer wheel must preserve exact monotonic deadlines. These
remain experiments for later work. Escaping tasks still allocate their own
frame and control block. Allocation failure of required objects preserves
the runtime panic path. The portable storage savings above are measured
only for the Linux x86-64 layout.
