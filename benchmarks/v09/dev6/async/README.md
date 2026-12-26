# Async, scheduler and readiness experiments

[Analysis](../../../../docs/performance/ASYNC6.md) · [Every row](../../reports/linux-x64-dev6/ASYNC.md) · [Trials](../../results/linux-x64-dev6/async.json.gz)

Run from the repository root on Linux x86-64 with glibc, POSIX threads,
GCC, Clang, LLVM opt, binutils, Cargo, Python 3.11+ and a descriptor limit
of at least 3,100. The [benchmark suite](../../README.md) uses the frozen dev.5
tree at `target/dev6/base` and the two release drivers. Cargo builds the
standalone Rust comparator offline with a separate lockfile. Its cached
Tokio 1.54.1 package included a lock for pin-project-lite 0.2.17, which
Cargo marks as yanked for new resolution. The comparator preserves the
Tokio package's locked dependency and checksum. This is a local benchmark
dependency and does not enter the tep compiler, runtime or distribution.
No external traffic is required.

```sh
set -eu
d=benchmarks/v09/dev6/async
p=target/dev6/async
python3 "$d/model.py"
"$d/check.sh"
python3 "$d/study.py" build
python3 "$d/study.py" check
python3 "$d/inspect_ir.py"
python3 "$d/study.py" measure
python3 "$d/fairness.py"
"$d/cli.sh" > "$p/cli.txt"
python3 "$d/report.py" > "$p/ASYNC.md"
```

The default measurement destinations are disposable paths in
`target/dev6/async`. The CLI cross-check uses the optimize skill's
`scripts/bench_compare.py`. Set `BENCH_COMPARE` to its location on another
machine. Change the CPU 4 affinity in `cli.sh` if unavailable. The main
study pins current-thread tests to the fifth available logical CPU or
the final one on smaller hosts. Multithreaded tests use all allowed CPUs.
Timing scripts share `target/dev6/measure.lock`. Keep unrelated compilation
and instrumentation jobs idle during the timing pass.

To regenerate just the published ledger from checked-in raw measurements,
run `python3 benchmarks/v09/dev6/async/report.py benchmarks/v09/results/linux-x64-dev6`.

## Scheduler

The [ordinary tep application](scheduler.tep), [C implementation](scheduler.c)
and [Tokio implementation](scheduler.rs) expose a uniform benchmark entry.
The harness passes a mode, page size and deterministic job seed. Encode the
first argument as `1000*batches + 10*workers + mode`.

| Mode | Work |
|---|---|
| 0 | A dependency chain of directly awaited arithmetic updates |
| 1 | The same chain with one yield in every child |
| 2 | A page of jobs yielding once, then an ordered join |
| 3 | A page of jobs with deterministic retry counts, uneven CPU cost and cooperative checkpoints |
| 4 | A runtime with idle workers during a 25 ms sleep |

Each invocation creates one executor and drops it after every page has
completed. A batch count of one measures fresh runtimes. Higher counts
reuse the executor and include its amortized setup and shutdown. There is
no queue of work deferred to a future timed invocation. Work is bounded
by a page. One cannot assume that pending events are scheduled identically
on all runtimes. The cooperative C implementation is specialized for this
workload. It allocates one array and directly publishes each page. It has
no general external waker support. Its mode 1 can fold a no-peer yield
into the next step. The report excludes those two C comparisons.

Mode 3 drives a job through one to three attempts, each containing one
to four blocks, each block applying an arithmetic recurrence 64 or 512
times. The first `job_id % 3` attempts simulate a retry. The last one
succeeds. Every block ends with a yield, including the final one. There is
no wall-clock backoff. Every implementation creates the same job IDs and
returns the same order-sensitive weighted total. An independent Python
recurrence checks every invocation. The `check` phase tests zero jobs,
boundary sizes and seeded randomized page sizes, seeds and worker counts.
The process aborts the study on failed execution, timeout or mismatch.

The [original driver](../../harness/driver.c) checks the checksum, performs
two warmups and times one complete call. A small [launcher](launch.c) uses
wait4 for lifetime RSS, user time, system time and voluntary/involuntary
context switches of the whole child, including warmups and workers.
Counters cover only the measured calling thread. Each counter vector is
cycles, retired instructions, branch misses and cache misses. A single
status code means unavailable or unscheduled and never counts as zero
activity. The [glibc census](../../dev4/heap.c) runs in a separate binary
for one complete call. Requested live bytes exclude OS stacks and allocations
internal to shared libraries. RSS excludes the census. The stack field
is a sampled lower bound for the calling thread. Do not compare build times
in this data because they include unrelated compiler work and Cargo cache
effects. Compiler binaries and links are identified by SHA-256.

`async.json.gz` includes randomized order strings, an implementation list
for decoding their indices, checksums, trial arrays and per-link memory
censuses. Seed 37 is primary. Seed 1907 repeats four cases at held-out
sizes. Each independently shuffled round measures all five languages.
A ratio interval uses the fifth and sixteenth ordered paired ratios in
20 rounds. The nominal 98.82% coverage assumes independent rounds with a
common continuous median. There is no family-wide correction and no claim
of replication on another machine. Heap figures for concurrent runs remain
single observations. No joint memory victory follows from these samples.

## Readiness, fairness and lifecycle

[The readiness probe](reactor.c) opens N local nonblocking Unix socketpairs,
registers one end of each, then writes one byte to every peer per round.
Each group of 64 kernel events is dispatched, all matching read flags are
consumed and all bytes checked. The first round warms the table. The probe
separates stand-alone key lookup from dispatch and the full transport pass.
Each descriptor is removed and reinserted with its old token checked for
absence. The workload counts local sockets, without a TCP listener or client.

[The progress probe](fairness.c) gives 2,048 tasks one to eight yields each.
It records submission to final poll and the maximum delay between successive
poll starts including the initial delay. A final assertion checks every poll
count and exactly one frame destruction. The extra timestamps affect costs,
so the instrumented records in `async-fairness.json.gz` are separate from
throughput trials. RSS samples are before submissions, after the first batch,
after all batches and after executor drop. The 512-batch case observes
1,048,576 completed jobs per build. One idle observation spans 50 ms.

[The sanitizer harness](check.sh) runs explicit ownership and registration
races, forced index-resize failure and real socket registration under
ASan/UBSan with leak detection, then TSan. The standard repository
concurrency suite also executes [the tep regression](../../../../tests/concurrency/async_frames.tep).
[The state models](model.py) enumerate relevant operation orderings. They
do not simulate an entire C memory model or replace stress testing.

`async-ir.json.gz` records static IR and machine-code observations for
both implementations. `inspect_ir.py` also leaves complete disassembly
under the two application directories for inspection. Names optimized
away from assembly have null static counts.

`async-steps.jsonl.gz` is the historical development log, separate from
the final executable study. Each line is `[kernel_id, n, reps, samples]`
from the portable systems driver with seed 17 on CPUs 4 and 6. Per-build
samples give elapsed nanoseconds per repetition, first-call nanoseconds,
and available per-repetition counters. The dot key is the archived dev.5
image. Intermediate names follow the optimization record in ASYNC6.md.
These short exploratory binaries were created while the workspace was
changing. The benchmark and checks above reproduce the release comparison.
Intermediate binaries remain local.
