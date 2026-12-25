# tep 0.9.0-dev.1 · Performance report

[Offline dashboard](../../benchmarks/v09/reports/linux-x64-dev1/index.html) · [Every comparison and regression](../../benchmarks/v09/reports/linux-x64-dev1/REPORT.md) · [CSV](../../benchmarks/v09/results/linux-x64-dev1/measurements.csv) · [Raw trials](../../benchmarks/v09/results/linux-x64-dev1/raw.json.gz)

**The largest measured gain was in ownership checking.** On a generated
function with 1024 independent records, rechecking the main body took
7.01 ms, down from 119.27 ms. The complete semantic check fell from
176.98 to 50.76 ms. Several allocation-heavy programs also improved.
Optimized C or Rust still led on most workloads, including the largest
application gaps. This experimental checkpoint makes no universal
performance or safety claim.

## What was measured

The reference was [0.8.0-dev.1 at 783eb31](BASELINE.md). The tests ran
on one i5-13420H Linux machine. Twelve runs produced 726 comparison rows,
3,441 implementation rows and 83,300 trial observations, including
repeats. There are 304,640 separately recorded loopback response events.
All 72,100 timed kernel samples have grouped caller-thread hardware
counters. Some compiler phases share a process, so observations across
rows are correlated. See the [methods](METHODOLOGY.md) and
[reproduction commands](../../benchmarks/v09/README.md).

A win requires a per-row interval that excludes equality. C uses the
faster of Clang and GCC. The rival language names the fastest observed
median when the best competitor beats tep. The two competitors may be
indistinguishable from one another. No global win-rate inference is
intended. The main kernel rows have 20 trials per participant at each
of three sizes. Repeats are separate.

| Main kernel matrix | Class | tep wins | C wins | Rust wins | Inconclusive | Faster than 0.8 | Slower than 0.8 | Unclear vs 0.8 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Portable | A idiomatic | 3 | 85 | 40 | 31 | 72 | 2 | 85 |
| Portable | B matched | 0 | 55 | 16 | 22 | 44 | 1 | 48 |
| Portable | C optimized | 0 | 3 | 3 | 0 | 3 | 0 | 3 |
| Native | A idiomatic | 4 | 79 | 44 | 32 | 75 | 4 | 80 |
| Native | B matched | 0 | 57 | 13 | 23 | 47 | 2 | 44 |
| Native | C optimized | 0 | 2 | 1 | 3 | 3 | 0 | 3 |

Of 258 rows per profile, portable tep beat the faster C compiler in
13 and Rust in 23. Native tep beat C in 16 and Rust in 30. It beat
**both** in three portable and four native rows. The [full tables](../../benchmarks/v09/reports/linux-x64-dev1/REPORT.md)
separate these decisions, include all losing rows and give individual
ratio intervals.

### Selected portable medians

Times are µs per full call including inputs generated inside the kernel.
The final column is the decision against the fastest control.

| Workload | N | 0.8 | 0.9 | Clang | GCC | Rust | Outcome |
|---|---:|---:|---:|---:|---:|---:|---|
| A · Vector growth | 8192 | 33.46 | 11.14 | 8.81 | 7.94 | 9.89 | C |
| A · Hash insert and lookup | 1024 | 24.98 | 11.45 | 5.33 | 5.00 | 19.66 | C |
| A · Search including text construction | 1024 | 15.34 | 3.72 | 0.98 | 0.87 | 4.26 | C |
| A · Replacement | 1024 | 33.15 | 11.64 | 8.81 | 8.53 | 13.60 | C |
| A · Formatting | 256 | 12.27 | 11.57 | 13.39 | 13.58 | 12.84 | tep |
| A · Float parsing | 256 | 18.14 | 16.33 | 11.22 | 10.85 | 2.99 | Rust |
| A · Sort and deduplicate | 1024 | 19.04 | 23.79 | 34.27 | 32.75 | 9.06 | Rust |
| B · Integer recurrence | 8192 | 13.09 | 13.10 | 13.11 | 13.09 | 13.05 | Inconclusive |
| B · Vector add | 4096 | 31.90 | 9.91 | 7.07 | 6.90 | 7.04 | C |
| B · Binary search with construction | 4096 | 14.03 | 2.91 | 0.97 | 1.41 | 1.17 | C |
| B · Heapsort | 1024 | 29.32 | 33.95 | 20.13 | 26.83 | 20.12 | Rust |
| C · Transposed matrix | 16 | 3.01 | 1.62 | 1.35 | 1.32 | 1.34 | C |

The fixed-seed formatting wins persisted in 60-trial repeats on both
profiles. Under varied seeds, only N = 1024 still won. The two smaller
rows yielded one C win and one inconclusive decision. The 131,072-byte
copy also won the initial native comparison. In longer repeats the
65,536 and 131,072-byte copies won on both profiles. The 65,536-byte
portable fill repeat just cleared the decision threshold, at 1.0036×
with interval 1.0001–1.0057×. The main matrix did not establish that
advantage. Repeat on independent hosts before relying on it.

## D · Applications

| Profile | tep wins | C wins | Rust wins | Inconclusive | Unavailable | Faster than 0.8 | Slower than 0.8 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Portable | 0 | 8 | 13 | 6 | 6 | 4 | 0 |
| Native | 0 | 9 | 12 | 6 | 6 | 3 | 0 |

The existing search package improved at all three sizes on both
profiles. The 16,384-line portable run fell from 2.64 to 1.45 ms.
Portable parallel statistics at 16,384 values fell from 4.24 to
3.83 ms. The other application comparisons against 0.8 were inconclusive.
At 4N portable JSON formatting took 1.74 ms against 0.78 ms in GCC
with yyjson. CSV analysis took 4.86 ms against 1.41 ms in Rust.
The two tep-only applications are the multi-file worker and the
SQLite task service. They account for the unavailable rows.

For 256 requests per trial the portable HTTP service delivered about
16,140 keep-alive requests/s with a 132 µs individual p99. Fresh
connections delivered about 11,794 requests/s with a 171 µs p99.
Task API p99 was 239 µs. These are local observations including client
costs. The concurrent HTTP result against competitors was inconclusive.

## E · Deployment and configuration

A 60-trial Wasm repeat measured tep's count of 65,536 bytes at 23.64 µs
against Clang's 26.71 and Rust's 26.70 µs. The ratio interval was
1.124–1.137×. All three count sizes favored tep in both runs. They
were inconclusive against 0.8. All three escape rows remained
inconclusive. The host has no corresponding GCC Wasm backend.
C led both native startup cases, and the freestanding trace launch
was inconclusive. The stripped empty executable was 14,264 bytes for
both versions. The freestanding static archive was 4,966 bytes and
the stripped executable 8,704 bytes. The [size analysis](BOTTLENECKS.md)
includes the competitor figures, stack and glibc measurements.

The tuning experiment covers four kernels at N. Numbers below are tep
µs per call. Compare configurations descriptively because they were
measured in separate runs. Each configuration also has all five
implementations in the detailed report.

| Workload | O2 | Portable O3 | LTO | Static | PGO |
|---|---:|---:|---:|---:|---:|
| Integer recurrence | 13.28 | 13.10 | 13.19 | 13.16 | 13.12 |
| Vector addition | 10.81 | 9.91 | 8.46 | 9.82 | 9.67 |
| Heapsort | 28.02 | 33.95 | 25.44 | 34.23 | 28.46 |
| Transposed matrix | 3.51 | 1.62 | 1.67 | 1.58 | 3.00 |

LTO narrowed the vector-add gap to 0.8, which also benefits from
exposing the runtime helper to the optimizer. PGO regressed the
transposed case relative to the ordinary portable run. No default
optimization level or linking policy changed.

## F · Compiler and editor

| Measurement | 0.8 median | 0.9 median | 0.8 / 0.9 interval |
|---|---:|---:|---:|
| Ownership recheck, N = 1024 | 119.27 ms | 7.01 ms | 16.57–17.58× |
| Complete semantic check, N = 1024 | 176.98 ms | 50.76 ms | 3.45–3.56× |
| Fresh hello output directory | 112.92 ms | 99.56 ms | 0.95–1.24× |
| Unchanged receipt | 11.46 ms | 11.54 ms | 0.91–1.07× |
| Private edit | 113.82 ms | 99.83 ms | 1.02–1.17× |
| LSP incremental edit to diagnostic | 57.52 ms | 44.03 ms | 1.28–1.34× |
| REPL expression | 56.30 ms | 41.69 ms | 1.32–1.38× |

The new compiler's median peak RSS for the matrix check was 24,798 KiB,
against 25,050 KiB for 0.8. The 32-specialization check improved from
58.67 to 44.20 ms, and the 60-trial repeat from 56.48 to 41.99 ms.
The initial isolated 1,024-query trait measurement went from 125.19
to 133.53 µs. The larger repeat after rebuilding the helper without
its unused LLVM crate dependency went from 124.21 to 91.19 µs.
**The direction is unresolved.** Keep both observations. Unification
and constant-query timing differences were inconclusive.

## Regression review

The [full ledger](../../benchmarks/v09/reports/linux-x64-dev1/REPORT.md#regression-review)
flags 33 slower rows including repeats. The main portable regressions
were heapsort at 1024 and sort/dedup at 1024 and 2048. Native regressions
were heapsort at 1024 and 2048, binary heap at 1024 and all three
Option/Result sizes. Other flags include the 512-record LLVM probe,
trait queries, static heapsort, and slower small native formatting
repeats against 0.8. The [controlled relinks](BOTTLENECKS.md#reproducing-the-adverse-results)
show that moving identical kernel objects can reverse several sort
comparisons. No padding was added to the compiler or headline runs.

One portable `parstats` executable triggered the stripped-size warning
at three input sizes. It grew from 64,032 to 68,128 bytes. Its text
grew by 800 bytes and the start of read-only data advanced by a
4,096-byte page. No direct allocation-count or requested-byte alert
was triggered. Resource checks are descriptive and limited to observed
metrics.

## Correctness and next work

The [optimization ledger](BASELINE.md#optimization-ledger) covers the
seven retained interventions and two slower replacement prototypes
that were removed. The checks caught a duplicate memcpy declaration
and a release-only AArch64 address-alignment fault. Shared intrinsic
lowering and strict bare-target alignment fixed them. A loopback
test also failed during an overloaded concurrent compiler rebuild
with a connection refusal. Its isolated rerun and subsequent full
workspace runs passed.

- Locked debug and release suites passed 258 tests each. The original
  baseline passed 253 each. Formatting and Clippy with warnings denied
  passed. The harness's five tests and byte-identical archive replay
  passed. The regression gate fired as intended.
- 63 differential examples, 83 sanitizer checks, 32 concurrent programs
  including TSan and three link checks passed. The separate benchmark
  sanitizer matrix passed 2,236 reference and 2,580 candidate checks.
  Seeded differentials compared 100 move/repair programs, 128 Unicode
  cases including capacities and 573 decimal cases per runtime.
- All 15 application packages passed in development, release and
  sanitizer modes. Each run included 41 package tests and task API
  integration with 64 HTTP checks, concurrency, persistence and rollback.
- IR and objects passed for 17 targets. Hosted x86-64 and four emulated
  Linux architectures exercised C callbacks and layout. Browser Wasm,
  WASI, freestanding images, QEMU kernel checks and 14 board cases passed.
- Eleven templates, nine book programs, ecosystem checks, extension
  tests, VS Code diagnostics and GDB breakpoints, and the Node and
  browser playground tests passed. The standalone dashboard was checked
  for filtering, history, scaling and a narrow viewport.

Start dev.2 with prelude checking and dependency invalidation. Follow the
[prioritized dev.2–dev.8 plan](OPTIMIZATION_PLAN.md) for machine-code,
allocation, library, scheduler and deployment work. The data leave native
ARM, macOS and Windows performance, isolated server-only throughput,
all-host repeatability and several attribution questions open.
