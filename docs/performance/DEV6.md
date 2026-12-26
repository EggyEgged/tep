# tep 0.9.0-dev.6 · Concurrency, parallel execution and networking

[Offline dashboard](../../benchmarks/v09/reports/linux-x64-dev6/index.html) · [Historical rows](../../benchmarks/v09/reports/linux-x64-dev6/REPORT.md) · [Adverse results](../../benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md) · [Application results](../../benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md) · [Reproduction](../../benchmarks/v09/dev6/README.md) · [Validation](../../benchmarks/v09/results/linux-x64-dev6/validation.json)

On this Linux x86-64 host, dev.6 was **faster than dev.5 in 47 of 516
comparisons**, with 469 unresolved and no separated primary slowdown.
The replay confirmed 43 of those gains. Integer sorting and parallel
reductions account for 24 primary improvements. Peak live heap fell in
78 rows and tied in 438.

Against the best of GCC, Clang and Rust, dev.6 recorded **62 timing wins,
311 losses and 143 unresolved comparisons**. Of the wins, 55 repeated
in the second run. Fifty-one were faster with equal or lower live heap.
None met the strict joint requirement for speed, live heap and RSS.
This checkpoint improves specific programs. The best control still leads
on most measured workloads.

## Reading the scoreboards

The historical denominator stays at 516. The program contracts, sizes,
portable and native profiles, and observers are unchanged. There are
seven tep builds from 0.8.0-dev.1 through this checkpoint plus optimized
GCC, Clang and Rust. Each uses its own compiler, library and runtime.
The [published dev.5 study](DEV5.md) recorded 59 time wins, 48 time wins
with no extra live heap, 18 strictly lower live peaks, 330 time losses
and no strict joint wins against all three controls. Those observations
belong to an earlier session. All within-row changes below use a fresh
run of the frozen, uncommitted dev.5 tree beside the candidate.

| Against | Faster | Slower | Time open | Lower heap | Same heap | Lower RSS | Faster and heap ≤ | Plus 64 KiB bound | Strict joint | Time confirmed |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| dev.5 | 47 | 0 | 469 | 78 | 438 | 12 | 47 | 3 | 2 | 43 |
| GCC | 124 | 253 | 139 | 30 | 294 | 0 | 95 | 4 | 0 | 116 |
| Clang | 89 | 236 | 191 | 30 | 294 | 0 | 65 | 3 | 0 | 79 |
| Rust | 127 | 197 | 192 | 72 | 294 | 516 | 101 | 101 | 36 | 117 |
| Best control | 62 | 311 | 143 | 24 | 294 | 0 | 51 | 2 | 0 | 55 |

A win requires separated median intervals or strictly separated observed
heap ranges. The best control may differ by metric. A tie is possible
only for identical constant allocation readings. Other overlap stays
open. Missing observations remain unavailable. A **confirmed** time win
also separates in the independent relinked replay. The 99% intervals
are marginal under a sign model. They do not establish simultaneous
coverage across 516 rows. The 64 KiB RSS tolerance is a separate,
predeclared bound. Strict joint requires all three of time, live heap
and RSS to be lower. [Exact rules and flags](../../benchmarks/v09/dev6/README.md#decision-procedure)
and [every pairwise difference](../../benchmarks/v09/results/linux-x64-dev6/gaps.csv)
are available.

The two joint wins over dev.5 were 512 spawned jobs in the portable
and native profiles. Only the portable timing separated again on replay.
Against the three controls, the two wins under the 64 KiB RSS bound
were both profiles of `sort_dedup` at 1,024 elements. Neither establishes
an RSS reduction. The 516 RSS wins against Rust include the cost of
each complete benchmark executable, its linked runtime and startup.
The [image sizes](#build-cost-and-deployment) differ substantially.

## What changed in ordinary programs

Portable medians in microseconds. The two right columns give the primary
and replay decisions against dev.5. The systems geometric mean of
dev.5 time divided by dev.6 time was 1.290× across 132 rows.
Compute and library ratios were 0.999× and 1.000×. Geometric means
include all observations, including unresolved rows.

| Work | N | dev.5 | dev.6 | GCC | Clang | Rust | Primary | Replay |
|---|---:|---:|---:|---:|---:|---:|---|---|
| async_spawn_yield | 128 | 53.23 | 37.79 | 0.88 | 0.84 | 21.43 | open | open |
| cancel_child | 2048 | 473.40 | 331.64 | 27.21 | 28.42 | 48.38 | open | open |
| future_poll | 2048 | 34.55 | 16.49 | 3.37 | 5.42 | 102.68 | win | win |
| atomic_two_threads | 16384 | 822.30 | 354.27 | 539.65 | 501.16 | 360.44 | win | win |
| mutex_two_threads | 4096 | 662.88 | 659.87 | 356.14 | 387.79 | 271.02 | open | open |
| thread_pool | 256 | 221.39 | 174.65 | 17.05 | 16.77 | 18.52 | win | win |
| bounded_channel | 2048 | 510.82 | 435.66 | 415.87 | 387.01 | 97.22 | open | open |
| parallel_sum_2 | 262144 | 283.77 | 225.11 | 224.56 | 206.27 | 210.78 | win | win |
| parallel_sort_2 | 8192 | 273.65 | 39.08 | 135.02 | 139.11 | 79.65 | win | win |
| buffered_lines | 2048 | 378.07 | 134.26 | 136.19 | 124.53 | 184.04 | win | win |
| http_parse | 128 | 111.60 | 107.49 | 33.06 | 32.78 | 49.38 | open | open |

### Tasks, suspension and readiness

The [async study](ASYNC6.md) follows reference ownership, linearization
and waker publication. Directly awaiting a small scalar leaf can embed it
in the pinned parent. The compiler leaves escaping and drop-bearing child
futures on the general path. Poll-local temporaries can stay out of the
frame. The runtime moves a queue reference into active polling, uses a
single registration slot for the consuming join, coalesces self-yields,
creates a cancellation registry on demand and indexes descriptor events
by generation. A sustained stream of immediate root wakes now gives the
reactor a turn after 64 wakes.

A 32,768-child chain needed three allocations in total after the change,
down from 32,771. The immediately ready chain took 325.94 → 133.26 µs
and the yielding chain 591.35 → 230.84 µs. On one current-thread executor
the [independent process check](../../benchmarks/v09/results/linux-x64-dev6/async-cli.txt)
measured 1,048,576 spawned jobs at 225.75 → 153.50 ms. Every one-yield
job still suspends. The 128-job scheduler application took 21.29 µs
against Tokio's 26.71 µs and the specialized Clang FIFO's 0.65 µs.
At 512 retry jobs tep took 1,123.74 µs and Tokio 949.22 µs. All eight
worker-pool comparisons against dev.5 remain open under the separate
application dashboard rule. Four-worker observer p99.9 fell from 4,464 to
4,232 µs, but the worst observed scheduling gap grew from 822 to 1,389 µs.

The historical Clang queue stores simple state records in one array.
It has no independently owned join handles, remote cancellation or
reactor. The C and Rust cancellation controls follow a parent pointer
without maintaining the same concurrent cancellation registry. Keep
those costs in the historical totals and use the [Tokio comparison](../../benchmarks/v09/reports/linux-x64-dev6/ASYNC.md)
to examine a general executor.

A large gain also exposed the next limit. With 1,536 ready local
socketpairs, generation-indexed dispatch took 1,795.7 → 158.8 ns per
descriptor, an 11.35× paired improvement. Including send, wake dispatch
and read gave 3,360.3 → 1,371.0 ns. The latter leaves roughly 1.21 µs
outside dispatch. At 64 sockets the intervals overlapped. Extra index
capacity costs memory after the connections close.

### Shared memory, worker pools and channels

The [concurrency report](CONCURRENCY.md) documents memory orders,
linearization points, transfer and destruction. Native atomic operations
retain the requested ordering. A compile-time assertion checks the shared
owner layout used for direct projection. The two-thread test includes
creation, a common AcqRel counter and join. Its historical Rust control
is a closer comparison than the C queue in the spawn case. A cache line
still has to move between cores when ownership changes. The CPU events
do not measure cache coherence traffic directly.

In the pool comparison, C and Rust construct one job batch before the
workers run. tep submits individually joinable tasks. The 256-job gap
includes that difference. A persistent pool changes startup costs,
while moving many one-element work items through one queue can dominate
their computation. Claiming batches from a relaxed ticket counter moves
publication and completion back to the enclosing fork and join. It cuts
the number of scheduled tasks without relaxing callback requirements.
At four workers the tiny-chunk test took 3,239 → 24.45 µs. Rust's static
partitioning still took 12.19 µs. The [scaling and replay report](../../benchmarks/v09/reports/linux-x64-dev6/SYNC.md)
also covers 512-byte messages, imbalance, single-slot and rendezvous
traffic, unbounded growth, teardown, worker storage and synchronization.

The first measured advantage over a single worker in the shared compute
fixture came at 4,096 elements for two and four workers and 65,536 for
12. These are sampled crossovers. At 262,144 elements four workers took
484.34 µs, versus 695.21 for 12. The four-worker streaming rate was
35.22 GB/s of logical traffic and fell to 28.96 GB/s with all hardware
threads. The [scaling table](../../benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md#multicore-scaling)
scores speedup relative to each build's own one-worker result. It also
reports weak scaling. The machine combines performance cores, efficiency
cores and SMT siblings.

### From a regression to a direct parallel callback

The [first complete run](../../benchmarks/v09/results/linux-x64-dev6/before-callbacks)
had 40 timing wins and four losses against dev.5. All four losses were
two-worker reductions at 131,072 and 262,144 elements. The largest took
328.76 → 372.93 µs in the native profile. In a separate instrumented
reproduction all 144 dev.5 observations with four CPUs available used
three active participants. The caller could join two worker threads.
All 144 dev.6 observations used two. Restricting both images to two
physical cores left parity inside the paired intervals on all four rows.
The native 262,144-element ratio interval shifted from 0.870–0.900 to
0.965–1.029. See [participation traces](../../benchmarks/v09/dev6/sync/participation.json.gz).

Adding another participant would confound the comparison with the
two-lane C and Rust controls. Inspecting generated code showed that a
stateless `.map(|x| *x * *x)` still made an indirect call per element.
A literal parallel callback now retains its lifted symbol in a closure
with an empty capture tuple. The chunk body can call it directly and
LLVM can inline it. Runtime function pointers stay dynamic. This leaves
the checked multiply, checked sum, captures and result ordering intact.
The [test](../../tests/concurrency/par_callbacks.tep) covers shared and
moved captures, a stateless filter and map, an explicit function pointer
and unit values. Negative checks cover mutable and non-shareable captures.

In the final primary run the native 262,144-element comparison moved
to 325.28 → 272.88 µs, and 131,072 elements took 177.85 → 145.91 µs.
All 24 parallel sum and integer sort rows improved over dev.5. The six
integer sort rows also beat all three controls. For 8,192 integer keys
the native medians were 281.80 → 35.37 µs against Rust's 80.28 µs.
The new sort avoids the general comparator and a full merge buffer.
For primitive integer order, identical keys have no distinct payload to
reorder. Custom comparison remains on the stable merge path.

A separate correctness fix keeps the default rounded last partition
within the input. A 17-element input with four workers could previously
produce a count of 31. The regression test now requires exactly 17.
Explicit chunk sizes and the order of valid outputs are preserved.

## Buffered file I/O

The [initial 16,384-line profile](../../benchmarks/v09/results/linux-x64-dev6/lines-original.json.gz)
used the checksummed systems driver. Of 943 samples, 251 were in
`read_byte`, 199 in the line reader, 143 in the writer, 118 in UTF-8
validation and 28 in decode. These five account for 78.4%. Shared or
unsymbolized code contributed 183 more. Its cost cannot be attributed to
an allocator or syscall from that profile. Reading 256 KiB once at an
assumed 30 GB/s takes about 8.7 µs. That optimistic transfer floor
excludes file creation, writes, validation and 16,384 separate owned
results.

The first hypothesis was that bulk appends could recover 10–15% of the
time. The next was that scanning initialized spans with `memchr` and
decoding contiguous lines in place could cut the remaining time by
one third to one half. A fast ASCII tail could remove most scalar checks
on short records. A borrowed-line redesign would also avoid the final
owner, but returning a reference tied to the next refill changes the API.

| Development step | Median µs | Reason |
|---|---:|---|
| Frozen dev.5 | 1,462.13 | Per-byte read and write paths |
| Bulk buffer writes | 1,283.11 | Copy a span up to the available room |
| Find newline in the readable prefix | 605.60 | Decode contiguous input and retain scratch only across refills |
| Two bounded ASCII loads | 403.86 | Cover the last 8–16 bytes after vector validation |
| GCC / Clang / Rust | 402.41 / 399.06 / 601.09 | Same generated bytes and checksum in the pilot |

The first two changes together crossed 2×. [Reprofiling the scanner](../../benchmarks/v09/results/linux-x64-dev6/line-pilots.json.gz)
identified short-tail validation. The last pass left 91 of 196 samples
in shared or unsymbolized code, 44 in validation and 26 in the reader.
The two possibly overlapping loads stay in bounds. Non-ASCII bytes fall
back to full decoding. The C control reuses getline storage. The tep
reader still transfers an owned UTF-8 string on each successful read.

The reader scans at most one byte beyond the remaining line budget.
An excess CR consumes the same lookahead as before, including a non-LF
byte. EOF preserves a final unpaired CR. The [differential test](../../tests/runtime/buffered_spans.py)
compares subsequent reads on 139 files at seven capacities and seven
limits. Exact-size ASan and UBSan inputs produced 427,809 checks each
for the vector and scalar UTF-8 paths.

## Applications and services

The ordinary [worker applications](../../benchmarks/v09/dev6/apps/README.md)
cover eight workloads with 16 primary rows and eight held-out rows. Time
includes process startup, input, worker creation, output and exit. These
are filesystem-cache observations. The placement of physical files and
cold disk service were outside the experiment.

| Batch | dev.5 ms | dev.6 ms | Best C or Rust ms | Interpretation |
|---|---:|---:|---:|---|
| Search 16,384 lines | 1.548 | 0.930 | 1.152 | Faster than all three controls at this size |
| Search 65,536 lines | 3.069 | 1.759 | 2.091 | Faster than dev.5, open against best |
| Mixed read and hash, 65,536 lines | 2.796 | 1.722 | 1.981 | Both primary comparisons open |
| JSON, 131,072 values | 1.287 | 1.264 | 1.192 | Both comparisons open |
| CSV, 131,072 fields | 1.001 | 1.042 | 0.830 | Slower than best |
| Word counts, 131,072 tokens | 3.418 | 3.528 | 3.698 | Both comparisons open |
| Diffusion, 262,144 elements | 2.929 | 3.029 | 1.418 | Slower than best |
| Shared table, 32,768 increments | 6.621 | 6.661 | 4.658 | Slower than best |
| Bounded pipeline, 32,768 messages | 8.249 | 7.403 | 1.170 | Slower than best |

Both file search sizes improved over dev.5. Search and mixed I/O improved
on the held-out files. The smaller search win over all three controls
did not generalize to the held-out size. Six other applications had no
separated improvement over dev.5. They exercise work largely outside
the optimized line and task paths. For example, diffusion performs 16
checked stencil passes over each owned grid. It used a median 8,625 µs of
user CPU against Clang's 1,504 µs. The hot loop needs bounds and overflow
proofs before extending SIMD coverage.

The shared table serializes each increment. At 32,768 updates, median
voluntary switches were 4,260 against Rust's 596. The pipeline recorded
201 against ten for Rust. This is evidence to investigate blocking and
handoff costs. It does not identify a unique cause. Hash sharding and
batched delivery would need the same per-operation ordering, disconnect
and visible failure semantics. The CSV visitor performs general parsing
and callback dispatch for a control domain restricted to four unquoted
decimal columns. The [full application table](../../benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md)
contains each control, seed group, rate and decision.

### SQLite and response construction

The task schema is fixed. Building a generic object tree and walking it
again left 139 of 274 samples in shared or unsymbolized code, 27 in the
runtime buffer path, 20 pushing characters, 18 quoting and 39 in object,
subtree and emit routines. These groups cover 88.7% of the samples. Writing a fixed schema into one result buffer was expected to
remove most tree allocations. Reusing the generic tree would retain the
traversals. Caching full responses would require coordinated invalidation
and could change failure order. Moving work outside the transaction
could change which writes commit. The chosen path retains the transaction
and appends quoted values through `json.append_quoted` with the original
escaping and 4 MiB ceiling.

A list has one array node and 17 nodes per task. Above 5,882 tasks the
serializer takes the existing generic path to preserve node and size
error precedence. Direct comparisons covered 205 descriptions, UTF-8,
quotes and controls, size failure, the empty list and both sides of the
node boundary. At 4,096 records, the separate probe counted 327,691 →
4,107 requests and 25,956,525 → 1,048,749 cumulative bytes with
the same executable name in argv. Each extra response now needs one owned
allocation. The [standalone comparison](../../benchmarks/v09/results/linux-x64-dev6/encoding.json.gz)
took 273.90 → 27.07 ms for 150,000 records, 10.12× with a 95% interval
of 9.80–10.30×. In the new 25-sample profile, 12 were in quoting and
five in field emission. That small sample identifies where to look next,
with limited precision.

The initial Python clients reached 87% CPU per lane. Their trials remain
diagnostic. A new compiled generator stayed below 57% per lane. It opens
one connection per request, checks both the inserted and retrieved object
and verifies the full ID set. Twenty timed blocks per implementation
completed 192,000 requests across the two client counts. With one client
throughput rose from 13,353 to 14,695 requests/s. The three controls
were near 19,000. With four clients the median fell from roughly 36,200
to 33,400 and the intervals overlapped. Capture, SQL, dispatch and new
connections dominate a small response. The encoder change does not imply
a tenfold service gain. The C and Rust controls use a shared prepared
SQLite path implementing the measured POST, GET, 400 and 404 subset.
Only the tep example implements the full package contract.

### Local services

The [networking report](NETWORKING.md) separates incremental framing,
write completion, readiness, idle memory, TCP and UDP from the
end-to-end results. Eight persistent connections served a small HTTP
response at 124,395 → 170,607 requests/s and a cached 16 KiB file at
90,581 → 133,325 requests/s. Paired fixed-work ratios were 1.395× and
1.448×. Tokio led both. There was no resolved TCP or UDP throughput
change. A separate connection churn run observed roughly 22,500–24,900
successful connections/s on dev.6, including a checked HTTP reply.
That run supplies no independent comparative rank.

In the primary and replay sweep 4,152,274 of 4,206,720 offers completed.
The eight-lane limit dropped 54,446. None failed validation or timed
out. A full lane can reflect client scheduling as well as service time.
The follow-up at 1,000/s completed all 80,000 offers with at most 6.13%
of the generator core busy. Dev.6 met the 2 ms p99 budget in all HTTP
and TCP trials. Five static-file trials and one UDP trial missed it.
No lower-p99 winner separated at matched load. No throughput crown is
assigned from a capped generator. CPU and RSS efficiency require the
same eligibility checks. See [budget observations](../../benchmarks/v09/dev6/net/BUDGET.md)
and [per-CPU and per-MiB results](../../benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md#throughput-and-resource-efficiency).

The separate socket census found 47 → 32 allocation calls, 24,646 →
18,338 requested bytes and two → one send calls per warm small HTTP
request. These are linked call counts. They miss shared-library internals.
Two suspended frames still account for 16,864 B per idle HTTP client.
The [memory report](MEMORY.md) records the post-close resident set
and the allocation costs of retained timer and descriptor capacity.

## Regression and experiment ledger

The [ledger](../../benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md)
accounts for all 86 kernels and both series. Neither series had a
separated timing loss against dev.5. The four primary gains that remained
open on replay were portable four-worker sum at 65,536, native spawn
at 256 and 512, and native future polling at 1,024. Three other rows
separated in favor of dev.6 only in the replay. Across five placements
and six size/profile combinations, the ratio of dev.5 to dev.6 time
ranged from 1.163 to 1.317 for two-worker sum and 3.475 to 8.134
for two-worker sort. The [placement samples](../../benchmarks/v09/results/linux-x64-dev6/layouts.json.gz)
are diagnostics and do not add wins to the primary count.

The first candidate had 67 wins against the three controls. The final
count was 62. Both runs had six systems wins. Compute went from 20
to 18 and library from 41 to 38, even though all four corresponding
tep binaries and all control binaries had identical hashes across
the runs. These counts vary with the measurements. They give no evidence
that retaining a stateless callback changed unrelated programs.

Of 311 primary losses against the best control, 293 also separated on
replay. Portable integer parsing at 2,048 and native binary search at
4,096 reversed direction. In both cases dev.5 tracked the change in
dev.6 within 0.1 µs. The seed, link and trial order changed together.
The largest primary deficit, 447.37 µs for native TCP echo at 32, was
open on replay. Its dev.6 median changed from 697.88 to 164.85 µs.
Use the longer service trials for throughput and latency comparisons.

The largest repeated absolute deficits were 2,048 bounded messages
against Rust, the two-thread mutex against Rust and 2,048 cancellation
children against GCC. The first two used about 185,000 and 328,000
additional retired instructions on the caller in the primary run.
Workers have separate costs. The [portable samples](../../benchmarks/v09/results/linux-x64-dev6/diagnostics.json.gz)
placed 68 of 79 uncontended mutex samples in lock and unlock.
For 512 spawned jobs, the block-on loop, task finish and join poll
accounted for 39 of 82 samples and 24 were in shared or unsymbolized
code. The C queue removes much of this ownership work from its contract.
In the more closely matched scheduler tests, multiworker throughput and
the worst observed gap remain reasons to keep testing fairness.

The worker applications also had four apparent live-heap regressions.
Each was unresolved after 100 additional invocations per revision.
Two cumulative byte increases remained. The [retention study](MEMORY.md#concurrent-programs)
keeps those costs, the idle socket footprint and the single-process
traces separate from the kernel scores.

Measured alternatives, diagnostic variants and deferred work have
different evidentiary status.

* The first chunk scheduler reduced queue activity but lost on two-worker
  reductions. The final version preserves the active-lane budget and
  specializes stateless callbacks. Reinstating an extra computing thread
  would change the parallelism budget.
* [Async pilots](ASYNC6.md#optimization-record) show how per-task
  synchronization, polling and allocation changed across attempts.
  An immediate inline child is valid only under a lifetime proof. A
  general unpinned stack future or an unbounded ready queue would not
  meet the ownership or resource requirements. Larger scheduling changes,
  including timer wheels, remain hypotheses.
* [Channel and pool experiments](CONCURRENCY.md) explain why notification
  and waiter accounting changed while mutex-protected FIFO and disconnect
  predicates remain. No broad claim of a lock-free implementation follows.
* [HTTP experiments](NETWORKING.md) preserve error precedence, byte limits,
  short writes, TLS verification and portable fallbacks. The static
  benchmark serves a preloaded file. Kernel file transfer, io_uring and
  physical NIC performance have no demonstrated advantage in this study.
* The comparison generator originally inherited a roughly 29 MiB Python
  high-water mark in its child process measurements. A small native
  wait4 parent replaced it before collecting SQLite comparison RSS.
  The Python client's separate throughput measurements are retained to
  show the effect of generator cost.

## Build cost and deployment

The release driver SHA-256 is
`338da52d04ab18c87712ab5b099ad4ac5de59ab30d2de37b51b8bef9dcc571a4`.
Both the initial and final measurements use local compilers. The
[compile latency study](../../benchmarks/v09/results/linux-x64-dev6/latency.json.gz)
measured a build-and-run speed ratio of 0.994× with a 95% interval of
0.954–1.059×. Fresh check medians were 6.972 → 7.034 ms. Unchanged
incremental checks took 2.841 → 2.890 ms. None of the nine measured
compiler activities had separated intervals. The per-image build
durations in the raw matrix are single observations.

| Stripped portable benchmark, bytes | dev.5 | dev.6 | GCC | Clang | Rust |
|---|---:|---:|---:|---:|---:|
| Compute | 51,520 | 51,520 | 26,896 | 39,184 | 349,296 |
| Library | 96,600 | 96,600 | 27,072 | 27,072 | 402,560 |
| Systems | 150,824 | 154,928 | 35,544 | 35,624 | 488,552 |

The 4,104-byte systems increase is a cost of this checkpoint. These
images link a timing driver and a group of kernels. They cannot predict
a single small application's size. The separate program checks
[rebuild previously measured applications](../../benchmarks/v09/results/linux-x64-dev6/identical.json)
to verify byte identity after the final callback change.

## Confidence and validation

All 46 commands in the [validation log](../../benchmarks/v09/results/linux-x64-dev6/validation-logs.json.gz)
succeeded. After an interrupted shell, 30 completed checks were retained
and the remaining 16 ran again in full. Both locked workspace profiles
passed 299 tests. All 15 application packages passed in development,
release and sanitizer runs. The concurrency suite checked 37 programs
under both profiles, LLVM verification, ASan, UBSan and TSan, and three
link checks. The kernel probes added 2,580 checks under ASan, leak
detection and C UBSan. The compiler differential ran 63 programs.
The edit oracle matched 83 accepted and 24 rejected edits.

The [ring and handle model](../../benchmarks/v09/dev6/sync/model.py)
visited 4,792 channel states and 15 handle states. The [async model](../../benchmarks/v09/dev6/async/model.py)
covered 32 join paths, 60 pending transitions and 90 registry orders.
Additional race, failure injection and lifetime tests appear in the
three implementation reports. The models abstract over the compiler,
OS scheduler and hardware memory model. Sanitizers observe executions.
Neither method proves freedom from races or starvation.

The framing differential matched 155 synchronous and 155 asynchronous
cases, eight client cases and four fragmented verified TLS cases.
TLS throughput is outside this contract. Rustfmt, Clippy with warnings
denied, C interoperability, CLI modes, templates, the editor, compiler
playground and browser smoke tests are separate checks.

The strongest evidence here is native execution on one Linux x86-64
machine. Linux aarch64, armv7, i686 and riscv64 ran under QEMU with
guest libraries. Kernel and board results also come from emulation.
WASI and browser modules ran in local engines. The GNU Windows x64 driver
cross-linked with linker option warnings. Wine exercised the compiler,
interpreter and local toolchain. The macOS arm64 driver cross-linked with
an SDK discovery warning. Neither desktop target ran on native hardware.
Object generation across 17 targets says nothing about untested target
runtime paths. Real-device scheduling, native kqueue and Windows I/O,
physical NICs, production TLS throughput, power and thermal behavior
remain unverified.

The experiment directory holds the [measurement scripts](../../benchmarks/v09/dev6),
[complete raw archive](../../benchmarks/v09/results/linux-x64-dev6) and
[checksums](../../benchmarks/v09/results/linux-x64-dev6/SHA256SUMS.txt).
The [next experiments](OPTIMIZATION_PLAN.md#090-dev7--binary-size-and-deployment)
prioritize footprint, deployment and an independent competitive rerun.
