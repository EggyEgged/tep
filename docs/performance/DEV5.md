# tep 0.9.0-dev.5 · algorithms and standard library

[Offline dashboard](../../benchmarks/v09/reports/linux-x64-dev5/index.html) · [Complete scoreboards](../../benchmarks/v09/reports/linux-x64-dev5/REPORT.md) · [Regressions](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md) · [Additional studies](../../benchmarks/v09/reports/linux-x64-dev5/SUPPLEMENT.md) · [Reproduction](../../benchmarks/v09/dev5/README.md)

**25 December 2026, Linux x86-64.** Dev.5 won **59 of 516** time
comparisons against the fastest of GCC, Clang and Rust. The published
[dev.4 study](DEV4.md) had 33. A separate replay with fresh inputs and
no hardware counters confirmed 52 of these 59 wins. The fastest control
still won 330 primary rows. No comparison established strictly lower
time, peak live heap and RSS than all three competitors together.

The geometric mean speedup over the frozen dev.4 build was **1.1144×**.
All 92 separated improvements were in library kernels. The largest
application change was CSV statistics. On 131,072 rows the portable
example took 10.065 ms against 34.57 ms for dev.4 and 12.08 ms for Rust.
The implementation visits fields directly. It still reads the whole
input into memory.

## Which comparisons improved

Each row is one of 86 kernels at N, 2N or 4N, built portable or CPU-native.
Time and RSS columns give wins / losses / unresolved. Heap gives wins /
losses / constant ties / unresolved. All primary measurements are
available. Ratios divide rival time by dev.5 time and include unresolved
rows. The best control can differ by row and metric.

| Against | Time | Geometric mean | Peak live heap | Peak RSS | Faster + heap ≤ | Also RSS within 64 KiB | Strict joint |
|---|---:|---:|---:|---:|---:|---:|---:|
| dev.4 | 92 / 7 / 417 | 1.1144× | 18 / 0 / 476 / 22 | 4 / 0 / 512 | 92 | 9 | 4 |
| GCC | 115 / 279 / 122 | 0.7895× | 24 / 198 / 294 / 0 | 0 / 77 / 439 | 90 | 3 | 0 |
| Clang | 83 / 263 / 170 | 0.7846× | 24 / 198 / 294 / 0 | 0 / 69 / 447 | 61 | 2 | 0 |
| Rust | 120 / 223 / 173 | 0.8777× | 54 / 168 / 294 / 0 | 516 / 0 / 0 | 97 | 97 | 30 |
| Best of three | **59 / 330 / 127** | **0.6495×** | **18 / 204 / 294 / 0** | **0 / 107 / 409** | **48** | **2** | **0** |

For time alone the corresponding win / loss / unresolved counts against
dev.3 were 129 / 4 / 383, against dev.2 269 / 9 / 238, against dev.1
270 / 9 / 237 and against 0.8 328 / 4 / 184. Geometric means were
1.2372×, 1.3876×, 1.3861× and 1.9314× respectively. The [full ledger](../../benchmarks/v09/reports/linux-x64-dev5/REPORT.md)
includes all memory measures, absolute changes and adverse extremes
for every rival and both profiles.

| Subset | Rows | Time vs dev.4 | Time vs fastest | Geometric mean vs dev.4 | Geometric mean vs fastest |
|---|---:|---:|---:|---:|---:|
| Compute | 198 | 0 / 0 / 198 | 20 / 117 / 61 | 0.9998× | 0.7254× |
| Library | 186 | 92 / 4 / 90 | 39 / 118 / 29 | 1.3460× | 0.8728× |
| Systems | 132 | 0 / 3 / 129 | 0 / 95 / 37 | 1.0052× | 0.3629× |

Portable builds won 29 time rows, native builds 30. Eight operations
beat all three controls at all six points. They were vector addition,
dot product, integer reduction, sort with deduplication, string splitting,
interpolation, short-float parsing and typed JSON round trips. The other
11 wins were native integer parsing at all sizes, binary heap at 1,024
in both profiles, portable replacement at 1,024 and 4,096, portable
hash set at 2,048, portable tree set at 512, native matrix multiplication
at 16 and native memory copy at 131,072 bytes. Small isolated wins are
sensitive to layout and host conditions.

## What changed in ordinary programs

Selected portable medians in µs include input construction, checksums
and cleanup where specified by the original contract. The final column
counts dev.5 instructions per call on the measured thread.

| Work | N | dev.4 | dev.5 | GCC | Clang | Rust | Instructions |
|---|---:|---:|---:|---:|---:|---:|---:|
| Sort and deduplicate | 1,024 | 18.090 | 4.408 | 33.352 | 34.897 | 9.012 | 79,184 |
| Hash lookup | 1,024 | 11.568 | 8.775 | 5.002 | 5.414 | 19.017 | 151,855 |
| Hash removal | 1,024 | 14.926 | 11.706 | 4.992 | 5.365 | 21.563 | 220,435 |
| Vector growth | 8,192 | 9.739 | 9.857 | 7.772 | 8.631 | 7.738 | 223,813 |
| String construction | 1,024 | 4.762 | 4.204 | 2.329 | 2.415 | 4.269 | 93,329 |
| Find | 1,024 | 3.608 | 1.164 | 0.868 | 0.953 | 4.078 | 26,481 |
| Split | 1,024 | 6.547 | 4.389 | 6.418 | 6.549 | 11.198 | 93,614 |
| Replace | 1,024 | 11.702 | 8.179 | 8.442 | 8.447 | 12.974 | 183,508 |
| UTF-8 validation | 1,024 | 10.289 | 5.505 | 4.426 | 5.927 | 8.507 | 120,066 |
| Interpolation | 256 | 10.668 | 2.031 | 13.409 | 13.019 | 12.495 | 44,660 |
| Integer parsing | 2,048 | 10.921 | 9.021 | 22.870 | 23.691 | 8.725 | 130,766 |
| Float parsing | 256 | 2.875 | 2.607 | 10.957 | 11.075 | 2.919 | 38,809 |
| Typed JSON | 128 | 10.519 | 3.167 | 7.607 | 7.916 | 4.152 | 54,935 |
| Owned CSV | 128 | 21.679 | 21.584 | 11.993 | 12.803 | 21.292 | 332,172 |

1. [Integer sorting](DEV5_COLLECTIONS.md) uses run detection, dense
   counting, bounded in-place radix partitioning and a comparison path
   with a worst-case guard. Generic comparators and user payloads retain
   their original behavior. At 4,096 items the paired sort-and-dedup
   median went from 192.646 to 15.236 µs. The historical C programs use
   qsort. An independent [distribution study](../../benchmarks/v09/reports/linux-x64-dev5/SUPPLEMENT.md#adaptive-sort-by-distribution)
   also gives C the adaptive implementation. At 16,384 uniform random
   values tep took 316.77 µs against Rust's 191.10. With many duplicates
   tep took 47.17 µs, close to GCC's 47.25 and Clang's 47.19.
2. [Bounded interpolation](DEV5_FORMAT.md) eliminates the private owner
   when the compiler proves all uses safe. The 256-row case went from
   778 heap requests to zero. In the final 177-sample profile 95 samples
   were in the caller and 82 in decimal conversion. Native float output
   preserves the current nine- or seventeen-digit spelling, including
   negative zero. Universal shortest output would break that contract.
   A difficult-fraction pilot slowed 2.7%. Short-float input already
   benefited from dev.4. The older 5.46× deficit no longer applied.
3. [Text and numeric transformations](ALGORITHMS.md) combine a shared
   block validator, reserved-capacity copies, bounded short moves,
   first-byte search and digit proofs. The final UTF-8 profile put
   31 of 180 samples in validation. The remainder was in the caller.
   Removing validation entirely would still leave construction and
   checksum dependencies. The public capacity and failure paths remain.
4. [Structured data](DEV5_APPS.md) can bypass document trees for JSON
   formatting and typed integer vectors. The direct decoder still
   accounted for 80 of 174 typed JSON samples. The general CSV table
   still owns strings. In its final profile 76 of 168 samples landed in
   shared or unsymbolized code and 30 in the writer. Consumers needing
   only aggregates can avoid owning fields with the new visitor.

## Applications and footprint

The largest original portable fixtures ran as complete processes. Times
are ms. RSS is the median of 20 additional process peaks in KiB. The
frozen application sources use their original library. New examples use
the new library interfaces. The controls retain their optimized programs.

| Work | N | dev.4 | dev.5 | GCC | Clang | Rust | RSS dev.4 → dev.5 | vs fastest |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| csvstats | 32,768 | 9.065 | 2.865 | 5.895 | 5.255 | 3.538 | 9,518 → 3,126 | Win |
| jsonfmt | 4,096 | 4.057 | 1.947 | 1.595 | 1.539 | 4.280 | 6,332 → 3,000 | Loss |
| wordfreq | 32,768 | 16.272 | 5.439 | 10.336 | 10.385 | 5.451 | 3,252 → 3,214 | Open |
| calc | 4,096 | 4.852 | 4.204 | 3.718 | 3.736 | 3.834 | 2,252 → 2,216 | Loss |

Across all 32 original and extended application rows, time improved
in 30 against dev.4 and remained unresolved in two. CSV statistics
beat all controls in both profiles at all four sizes. No other
application established a win against all three. On the larger native
fixtures the direct heap probes measured 655,407 → 29 requests for
CSV, 12,342 → 35 for JSON, 1,181,873 → 553 for word counting and
98,307 → 98,307 for calc. Borrowing saves repeated key allocation.
Keeping the input text alive dominates the word-count peak.

A [separate input experiment](../../benchmarks/v09/dev5/line_probe.py)
cut the 16,384-expression native calc run from 18.44 to 14.34 ms with
16,385 requests. Staging a line delayed an allocation error until after
the newline. On injected failure for `abc\nXYZ\n` the next byte changed
from b to X. The trial was rejected. [Raw comparison](../../benchmarks/v09/results/linux-x64-dev5/line-probe.json.gz).
A caller-owned input API with explicit consumption behavior could
address the cost without silently changing existing readers.

The [memory study](MEMORY.md) reports 18 lower and 294 tied live peaks
against the best controls. Six wins on both time and heap were typed
JSON. Another 42 time wins tied peak heap. Only sort and dedup at 1,024
in both profiles met the additional 64 KiB RSS bound. No row proved
lower RSS than both C builds. The expanded probe recovered all 18
missing comparisons by tracking storage returned by libc. They were
all heap losses. Dynamic-library internals remain outside the census.
A cache can free every owner and leave pages in the allocator. The
portable concentrated workload's arena grew from 16,838,656 to
22,487,040 B across 32 lifetimes, with zero client bytes left.

## Regression investigations

The [ledger](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md)
retains every adverse primary row. The five-link study varied both
placement and seeds for 56 rows, including all prior dev.4 time losses.
A second test compared 22 selected unrelocated object sections per
affected build. Sizes and section bytes matched after pairing method
identities. The test then placed those sections in matching order at
four offsets. Equal section bytes do not guarantee equal relocated
code, callees, branch history or scheduling.

* Portable box destruction at 1,024 went from 17.945 to 19.324 µs.
  Median retired instructions differed by less than one. Matching the
  selected section addresses yielded ratios of 0.986–1.011×.
* Native TreeSet at 512, 1,024 and 2,048 lost 4.72, 9.00 and 16.77 µs.
  At 2,048 both versions retired 2,579,520 instructions. All three
  sizes favored dev.4 in four ordinary placements and dev.5 in one.
  Matched positions yielded 0.988–1.018× across sizes.
* Native two-worker sort at 2,048, 4,096 and 8,192 lost 1.73, 5.83 and
  9.22 µs. Two losses persisted in the no-counter replay. Matching the
  selected sections reduced ratios to 0.987–1.027×. The parallel
  merge implementation is separate from the new integer vector sort.
  Calling-thread counters omit work on the other worker.

These results implicate placement, with scheduling also plausible in
parallel work. The replay introduced a loss on native hash set at 2,048
and reversed a primary win on native tree map at 2,048. The replay
speed ratio against dev.4 was 1.1118×, with 85 wins, four losses and
427 open rows. Against the fastest control it was 0.6499× with
56 wins, 315 losses and 145 open. No layout was selected for shipping
based on these observations.

The largest remaining relative time gap was portable async spawn and
yield, 62.101 µs versus Clang's 1.004 µs for 128 jobs. The largest
absolute gap was native two-thread atomics at 16,384, 805.967 µs
versus Rust's 348.937 µs. Cancellation at 2,048 used 214,904 more
peak live bytes than the smallest control. Scheduler startup, task
ownership, wakes and cross-core synchronization are the next targets.
The [roadmap](OPTIMIZATION_PLAN.md#priorities-for-the-remaining-checkpoints)
also covers table metadata, broad integer sorts, bounded I/O, deployment
and independent machines.

## Compiler cost and image size

Portable stripped group sizes changed from 50.31 to 50.31 KiB for
compute, 90.34 to 94.34 KiB for library, and 147.28 to 147.29 KiB
for systems. Native library rose from 94.32 to 98.34 KiB. Per-group
build times are one observation each and include code generation and
link work. The [compiler study](../../benchmarks/v09/reports/linux-x64-dev5/SUPPLEMENT.md#compiler-and-editor-cost)
uses repeated separate processes. Fresh project builds went from
36.23 to 36.63 ms, direct file builds from 36.26 to 36.94 ms and
private edits from 37.38 to 37.90 ms, all unresolved. The independent
build-and-run helper measured 1.002× with 95% bootstrap interval
0.984–1.017× and verified identical stdout.

The isolated ownership pass on 1,024 records regressed from 605.0
to 624.3 µs. A 40-round follow-up on CPU 4 again had higher medians
at 256, 512 and 1,024 records, with separated intervals only at 256.
On CPU 10 all three intervals overlapped. Ownership verification itself
was unchanged, while the compiler's program metadata and link layout
changed. The cause is unresolved. No compiler latency win is claimed.

## Evidence and limits

The [raw study](../../benchmarks/v09/results/linux-x64-dev5/raw.json.gz)
contains checksums, order, tool identities and all nine implementations'
139,320 process samples. [CSV](../../benchmarks/v09/results/linux-x64-dev5/measurements.csv)
includes per-call medians, p95, p99, throughput, user-mode counters,
heap, RSS, copies, sampled stack depth and stripped size. [Differences](../../benchmarks/v09/results/linux-x64-dev5/gaps.csv)
cover each historical and external rival. Measurements ran on one Intel
i5-13420H under the powersave governor. This host supplied complete
counter groups in all primary rounds. They exclude kernel and worker
time. Separate allocation, RSS, static frame and SIGPROF runs avoid
including those probes in timing. The [counter-free replay](../../benchmarks/v09/results/linux-x64-dev5/replay.json.gz)
adds 92,880 fresh processes on unused input seeds.

The 99% median sign intervals require strict separation for a time or
RSS win. Heap decisions use three observed ranges and exact constant
equality. An open interval is inconclusive. The 64 KiB margin was set
before timing. It compares the candidate upper RSS bound to the lowest
rival lower bound plus the margin. Kernel tails are per-call batch
averages. No suite-wide statistical guarantee, second machine or
physical memory-bus measurement is available.

The [validation record](../../benchmarks/v09/results/linux-x64-dev5/validation.json)
and [test output](../../benchmarks/v09/results/linux-x64-dev5/validation-logs.json.gz)
cover 297 workspace tests in each profile, 63 differential programs,
107 edits, 100 move and branch cases, 495 loop and 288 copy cases,
18,576 preflight checks, 2,580 kernel sanitizer checks, 9,528 integer
sort cases and 427,809 UTF-8 cases per validator. The application oracle
matched 635 process cases and 1,110 numeric inputs. The conversion
tests include 44,008 integer and 67,202 float renderings, 40,154 field
checks and 871 interpolation rows. Allocation failures, custom
serializers, typed limits and malformed Unicode are covered separately.

All 15 application packages passed development, release and sanitizer
runs. The concurrency suite passed 34 programs including TSan and three
link checks. Debug and release IR and object checks covered 17 targets.
Browser Wasm, WASI, SIMD, host C interop, four QEMU Linux guests, kernel
and board checks passed. The first parallel playground browser run read
Ready after a click. An unchanged retry and three more consecutive
runs passed. The offline dashboard and packaged VS Code extension passed
browser and editor tests respectively.

Linux x86-64 is the native distribution host. The Windows x64 linker
warned about ignored options. The driver passed version, checking,
interpretation, installation, verification and uninstall under Wine.
The macOS arm64 link warned about the missing Apple SDK. The macOS
executable was not run. Both cross-builds need native OS testing.
