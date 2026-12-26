# tep 0.9.0-dev.4 · runtime and memory

[Interactive dashboard](../../benchmarks/v09/reports/linux-x64-dev4/index.html) · [All 516 comparisons](../../benchmarks/v09/reports/linux-x64-dev4/REPORT.md) · [Regression investigations](../../benchmarks/v09/reports/linux-x64-dev4/REGRESSIONS.md) · [Memory model](MEMORY.md) · [Reproduce](../../benchmarks/v09/dev4/README.md)

**25 December 2026 · Linux x86-64.** The 512-yield case dropped from
517 allocation requests to **three**, independent of the number of
suspensions tested. Portable time fell from 195.03 to 13.56 µs.
The simpler C controls still completed the workload in 1.09–1.68 µs.
Dev.4 also improved short decimal parsing, binary heaps, typed JSON,
CSV and ordered collections. It did not establish broad superiority
over C or Rust.

## Timing scoreboard

A row is one kernel, size and profile. The 86 kernels ran at N, 2N and
4N with portable and CPU-native code. The cells show wins / losses /
unresolved for dev.4. All timing comparisons were available. No timing
tie is inferred from overlapping intervals.

| Compared with | Portable | Native | Both |
|---|---:|---:|---:|
| dev.3 | 43 / 3 / 212 | 35 / 14 / 209 | **78 / 17 / 421** |
| GCC | 48 / 149 / 61 | 48 / 150 / 60 | 96 / 299 / 121 |
| Clang | 34 / 139 / 85 | 28 / 144 / 86 | 62 / 283 / 171 |
| Rust | 48 / 130 / 80 | 45 / 128 / 85 | 93 / 258 / 165 |
| Best GCC, Clang or Rust | 17 / 180 / 61 | 16 / 182 / 60 | **33 / 362 / 121** |

The [CSV](../../benchmarks/v09/results/linux-x64-dev4/measurements.csv)
contains every implementation's medians, intervals, tails, throughput,
event medians and footprint observations. [Raw rounds](../../benchmarks/v09/results/linux-x64-dev4/raw.json.gz)
retain the complete order and checksums. Historical dev.3 used a
different number of implementations and rounds. Compare the new paired
builds directly. Historical win counts are not interchangeable.

### Selected medians in microseconds

| Profile and kernel | N | dev.3 | dev.4 | GCC | Clang | Rust |
|---|---:|---:|---:|---:|---:|---:|
| Portable future poll | 512 | 195.029 | 13.556 | 1.094 | 1.676 | 30.246 |
| Native future poll | 512 | 90.861 | 6.581 | 0.536 | 0.918 | 15.033 |
| Portable spawn and join | 128 | 95.418 | 45.547 | 0.782 | 0.763 | 15.984 |
| Portable cancellation | 512 | 121.344 | 84.880 | 15.079 | 13.273 | 16.023 |
| Portable pool | 64 | 89.826 | 66.898 | 17.490 | 17.701 | 17.581 |
| Portable decimal parse | 256 | 15.845 | 2.860 | 10.676 | 10.866 | 2.933 |
| Native decimal parse | 256 | 15.807 | 2.810 | 10.673 | 10.661 | 2.935 |
| Portable interpolation | 256 | 11.841 | 10.775 | 13.507 | 13.216 | 12.402 |
| Portable binary heap | 1,024 | 47.296 | 19.362 | 31.108 | 24.517 | 22.224 |
| Native binary heap | 1,024 | 46.545 | 18.278 | 28.927 | 23.965 | 21.133 |
| Portable ordered map | 512 | 51.292 | 34.581 | 60.537 | 61.698 | 18.062 |
| Portable CSV round trip | 128 | 38.316 | 21.604 | 11.936 | 12.709 | 21.033 |
| Portable JSON round trip | 128 | 23.376 | 10.563 | 7.622 | 7.962 | 4.130 |
| Portable HTTP parsing | 32 | 33.472 | 21.007 | 4.828 | 5.480 | 8.026 |
| Native hash set | 2,048 | 27.173 | 45.859 | 37.310 | 22.574 | 51.268 |

At N=512 portable future poll achieved about 73,766 complete calls/s,
with 17.81/18.51 µs p95/p99 batch averages. Its median interval was
12.48–15.07 µs against 172.18–231.12 µs for dev.3. CPU frequency and
scheduling vary across rows, particularly in the systems group. The
HTTP timing at 32 requests was unresolved against dev.3 despite the
lower observed median. The 64- and 128-request portable rows improved.

## What changed and why

Ranked by likely removable work, confidence and safety risk, the initial
experiments were direct self-wake and yield storage, eliminating parser
temporaries, sharing task storage, removing expensive conversion paths,
then changing collection traversal. Code placement was a diagnostic
control, never a means of selecting a winning binary.

1. **Async.** The [exploratory stages](../../benchmarks/v09/results/linux-x64-dev4/pilots.json.gz)
   isolated self-wake cost. On CPU 6 a borrowed wake without a reactor
   write cut the 512-yield median from 90.22 to 12.80 µs, with all 517
   requests still present. Encoding the nonescaping yield in the resume
   state took it to 10.02 µs and five requests. Embedding wakers removed
   one more request. Lazy descriptor storage, a queue-length snapshot
   and rearming only before possible sleep took 9.84 to 6.35 µs in the
   last paired pilot. Cancellation's intrusive links cut the 512-child
   pilot from 93.83 to 70.82 µs and 1,038 to 520 requests. These short
   pilots guide mechanism selection. The main study above is independent.
2. **Physical limits.** No additional allocation is necessary to suspend
   a direct yield. Three setup allocations remain. From 512 to 1,024
   yields the portable candidate added 41,984 instructions and 17,220
   user cycles, about 82 instructions and 34 cycles per yield. A six-wide
   retire model gives an optimistic 14 cycles for that instruction stream.
   Real dependencies, synchronization and re-entry still cost time.
   Removing suspension or skipping observable wakes would change the work.
   The [IR and linked instructions](../../benchmarks/v09/results/linux-x64-dev4/codegen.json.gz)
   show the removed child array, direct yield call and store to the root
   notification field. Stored futures retain the ordinary vtable path.
3. **Conversion.** In the baseline SIGPROF study 748 of 940 decimal samples
   fell in shared or unsymbolized code. The short exact-power path avoids
   the temporary terminator and locale conversion. Portable instructions at
   N=256 fell from 236,135 to 44,440, cycles from 59,885 to 10,782. The
   follow-up profile put 241 of 410 samples in the parser itself and 120
   in the caller. For formatting, 391 of 713 baseline samples were in the
   integer formatter. Two-digit extraction cut that share to 228 of 1,053.
   Allocation traffic is still high at 778 requests for 256 interpolations.
4. **Buffers.** At N=128 CSV retired 561,789 → 348,780 instructions.
   Typed JSON went from 367,760 to 176,542. The owned APIs still materialize
   results. C HTTP and Rust JSON controls have simpler domain-specific
   representations. The [memory study](MEMORY.md) records where references
   can replace internal copies, and where independent ownership is required.
5. **Collections.** Disjoint parent and child slices preserved heap comparison
   order and enabled a cheaper selection. At 1,024 items portable instructions
   fell from 377,944 to 308,099 and branch misses from 3,517 to 146.
   The observed reduction of 105,740 cycles exceeds the roughly 51,000
   cycles suggested by charging 15 cycles per avoided miss. Branches alone
   do not explain the difference. At 4,096 items Clang still led 93.18
   to 119.18 µs. AVL insertions stop updating ancestors when height is
   unchanged. Two hash probing experiments were discarded after mixed results.

## Memory and joint scoreboard

Each cell gives **wins / losses / ties / unresolved / unavailable** for
dev.4. Best compares against the lowest bound and lowest upper endpoint
among the three controls separately for each metric. A joint win needs
lower time, peak RSS **and** peak live heap. Any demonstrated disadvantage
counts as a joint loss unless an input is unavailable. Strict equality on
one dimension cannot contribute a win.

| Compared with | Peak live heap | Peak RSS | Cumulative bytes | Joint |
|---|---:|---:|---:|---:|
| dev.3 | 48 / 1 / 453 / 14 / 0 | 2 / 0 / 0 / 514 / 0 | 48 / 0 / 468 / 0 / 0 | 2 / 18 / 0 / 496 / 0 |
| GCC | 18 / 192 / 288 / 0 / 18 | 0 / 86 / 0 / 430 / 0 | 24 / 204 / 270 / 0 / 18 | 0 / 376 / 0 / 122 / 18 |
| Clang | 18 / 192 / 288 / 0 / 18 | 1 / 78 / 0 / 437 / 0 | 24 / 204 / 270 / 0 / 18 | 0 / 366 / 0 / 132 / 18 |
| Rust | 42 / 178 / 296 / 0 / 0 | 514 / 0 / 0 / 2 / 0 | 36 / 204 / 276 / 0 / 0 | 18 / 319 / 0 / 179 / 0 |
| Best C or Rust | 12 / 198 / 288 / 0 / 18 | 0 / 114 / 0 / 402 / 0 | 18 / 210 / 270 / 0 / 18 | **0 / 418 / 0 / 80 / 18** |

The two joint wins over dev.3 were replacement at 4,096 in both profiles.
The 12 live heap wins against all three controls were string building and
search. Request counts fell in 48 comparisons against dev.3 and matched
in the other 468. At 512 yields the observed 99.4% reduction in calls
saved 548 peak requested bytes. This is far below one 4 KiB page.
Native library group size rose from 92,488 to 96,584 stripped bytes.
The five other tep group images kept their stripped sizes.

A free outside the traced allocation set made heap comparisons with C
unavailable for buffered lines, file round trip and directory round trip
at all sizes and profiles. A small RSS can reflect executable layout
and library mappings even where a competing implementation allocates less.
See [memory definitions and retention](MEMORY.md) for the limits on
interpreting live bytes, copying, fragmentation, stack and process RSS.

## Regressions and sensitivity

All 17 primary time losses remain in the [ledger](../../benchmarks/v09/reports/linux-x64-dev4/REGRESSIONS.md).
The diagnostic uses the same objects, five placements and 20 shuffled
rounds per placement with varying inputs. Ratios here are descriptive.

* **Hash operations and sorting.** Native lookup, removal and set operations
  lost at all three sizes. Native sort/dedup lost at 1,024 and 2,048.
  Portable removal lost at 1,024. At native set size 2,048, retired
  instructions differed by about four in 328,000, while branch misses rose
  from about 520 to 2,110. Map insertion retained 566 bytes of code but
  moved from 0x39d0 to 0x3520. With a 144-byte shift, the native set
  ratio changed from 0.641 to 1.216. Portable moved the other way, from
  1.496 to 0.674. Each of the 12 losses reversed at this placement.
  This is consistent with address sensitivity. It does not identify a
  particular predictor structure. No special padding ships. At size 2,048
  the binary heap gain survived all five placements in both profiles.
* **Replacement.** Portable 1,024 and 2,048 remained slower across all five
  placements despite fewer instructions. At 1,024, removing the intermediate
  slice vector reduced peak requested bytes by 62.7% and removed 12 requests.
  The saving scales with size and both 4,096 cases improved on all three
  measures. This is a deliberate small-input time tradeoff.
* **String building.** Native lost at all three sizes. A difference of about
  one retired instruction per call and fewer than five extra branch misses
  do not establish a cause. The varied-seed ratios ranged from 0.943 to
  about 1.000. The small slowdown remains open for investigation.
* **Parallel sum.** The one observed higher live peak was 525,264 → 525,280 B
  on native two-worker reduction at 65,536. Both made nine requests for
  525,280 B. [100 additional processes each](../../benchmarks/v09/results/linux-x64-dev4/peak-repeat.json.gz)
  gave identical ranges of 525,248–525,280 B and medians of 525,280 B.
  Concurrent lifetimes can overlap differently. The 16 B loss did not
  replicate and remains counted above.

The [second-core and allocator study](../../benchmarks/v09/results/linux-x64-dev4/sensitivity.json.gz)
uses portable 2N workloads and varied inputs. On CPU 4 the set median fell
51.70 → 34.98 µs. On CPU 10 it barely changed, 81.48 → 79.09 µs. The
heap fell 121.03 → 49.47 and 203.90 → 100.16 µs respectively. With
TCMalloc on CPU 4 for **every** participant, dev.4 heap churn took
18.43 µs against 33.02 µs with glibc, while polling took 11.51 against
11.30 µs. The allocator is useful for diagnosis. The primary binaries
continue to use the system allocator.

## Applications, startup and sustained workloads

The [supplement](../../benchmarks/v09/results/linux-x64-dev4/supplement.csv)
is separate from the kernel counts. Portable medians below include process
launch, I/O and output. Each time in ms is followed by peak RSS in KiB from
a separate pass. These CLI controls use their own libraries. Outcomes
measure application behavior on the fixtures, including library choices.

| Largest input | dev.3 | dev.4 | GCC | Clang | Rust |
|---|---:|---:|---:|---:|---:|
| csvstats 32,768 | 18.53 / 10,562 | 9.91 / 9,514 | 6.21 / 3,940 | 5.53 / 3,922 | 3.78 / 3,042 |
| jsonfmt 4,096 | 5.15 / 6,974 | 4.15 / 6,328 | 1.58 / 3,840 | 1.65 / 3,810 | 4.48 / 6,622 |
| wordfreq 32,768 | 16.67 / 3,218 | 16.94 / 3,248 | 10.33 / 4,144 | 10.42 / 4,114 | 5.54 / 3,364 |
| calc 4,096 | 5.16 / 2,340 | 5.38 / 2,356 | 3.85 / 2,246 | 3.84 / 2,236 | 3.95 / 2,320 |

Of 24 comparisons, seven improved time and nine reduced RSS against dev.3.
The rest were unresolved. All six CSV times improved. The fastest control
led 22 times, with two unresolved. Dev.4 had lower RSS than all controls
in five cases, higher in ten and nine unresolved. The CLI study lacks
a complete cross-library heap trace, so it awards no joint wins.

Empty launch took 368.72 → 374.98 µs, argument handling 400.95 → 413.25 µs
and the freestanding image 162.49 → 156.17 µs. All were unresolved.
The stripped empty executable remained 14,264 B. The separate cache
experiment repeated allocations up to 32 lifetimes per process.
[Retention measurements](MEMORY.md#repeated-allocation-and-retention)
show why an empty application heap may leave tens of MB in the allocator.

## Compiler latency

[30 interleaved rounds](../../benchmarks/v09/results/linux-x64-dev4/latency.json.gz)
gave these release driver and phase-probe medians in milliseconds.
The reused harness calls the two versions dev2 and dev3 in the raw file,
respectively. All paired median intervals overlap.

| Operation | dev.3 | dev.4 | dev.4 99% interval |
|---|---:|---:|---:|
| Check 1,024 records | 7.209 | 7.153 | 6.874–7.305 |
| Ownership | 0.599 | 0.607 | 0.584–0.636 |
| Editor diagnostic | 2.006 | 1.979 | 1.917–2.093 |
| REPL expression | 0.895 | 0.908 | 0.883–0.966 |
| Fresh file | 36.963 | 36.916 | 36.359–37.620 |
| Fresh project | 37.133 | 37.108 | 36.284–37.850 |
| Unchanged project | 2.689 | 2.762 | 2.632–2.874 |
| Arithmetic project | 37.980 | 38.056 | 37.412–38.697 |
| Private edit | 38.253 | 38.136 | 37.293–38.618 |

A second build-and-run comparison gave a 0.991× ratio (0.972–1.012).
The **30 ms private-edit goal was missed by 8.14 ms**. In a separate
[20-edit profile](../../benchmarks/v09/results/linux-x64-dev4/private.json.gz)
the medians for Clang code generation and linking alone sum to 29.44 ms
(13.85 + 15.59). Semantic work took 2.12 ms, cache lookup 0.04 ms and the
driver 36.54 ms overall. Eliminating cache lookup cannot close the gap.
An experiment with persistent code generation or linking would need
independent output validation and isolation of project state. No cache
validation, debug information or dependency checks were bypassed.

## Evidence and validation

A clean dev.3 checkout at `2e1633d`, its runtime, libraries, drivers
and distribution files were copied into a read-only snapshot before
editing. The [protocol](../../benchmarks/v09/dev4/README.md) records its
identity, the rebuild procedure and limitations. Previous reports remain
unchanged. Measurements used one Intel Core i5-13420H running Linux x86-64,
glibc 2.44, GCC 16.2.1, Clang 23.1.7 and rustc 1.100.1. CPU frequency
was dynamic. The sensitivity test uses different physical cores of this
same package. No independent second system was available.

The five-way study checked 10,320 oracle cases, then used 77,400 timing
processes, 51,600 separate RSS processes and 7,740 live-heap probes.
Execution order was shuffled in each timing and RSS round. Timing and
RSS require separation of 99% median sign intervals, giving at least
95% simultaneous coverage of the five medians within one row for one
metric under independent stationary sampling. No suite-wide statistical
claim follows. Heap decisions compare empirical three-run ranges. Only
matching constant ranges count as ties. User-mode counters on the calling
thread can miss substantial work in the kernel, workers or subprocesses.
Cache misses were small on hot parser inputs. At 128 portable JSON items
the median fell from 2.10 to 0.32 per invocation. Instruction count
explains more of the available work than those misses alone.

[Validation record](../../benchmarks/v09/results/linux-x64-dev4/validation.json)
and [project checks](../project/validation.md) cover the following.

* Both workspace profiles passed 293 tests each. Formatting, Clippy,
  the handbook, templates, ecosystem, editor and playground checks passed.
* Differential checks covered 63 examples, 100 ownership cases, 573
  decimal cases, 128 Unicode cases, 40,009 decimal and 10,121 integer
  conversions, 23,133 generated text inputs and 83 valid and 24 rejected
  edits. [Loop and bulk-copy tests](../../benchmarks/v09/results/linux-x64-dev4/loops.json)
  matched 495 and 288 cases, including 239 allocation failures.
* The [async oracle](../../benchmarks/v09/results/linux-x64-dev4/async-oracle.json.gz)
  checked 432 boundary and randomized cases. Direct yields needed three
  requests across tested counts from zero through 4,096. Concurrency tests
  covered 34 programs in development, release, LLVM verification, ASan,
  UBSan and TSan configurations and three link checks. Pool tests exercised
  alignment, overflow, failure, join and concurrent disposal.
* Kernel checks passed 2,580 ASan, leak and C UBSan cases. All 15 app
  packages passed development, release and sanitizer checks, including
  taskapi restart and concurrent CRUD. Release mode checks, object and IR
  validation for all 17 targets, browser Wasm, WASI, SIMD, host C interop,
  four Linux QEMU guests, the kernel and three board checks passed.
* Linux is the native host. The Windows x64 cross-build emitted linker
  option warnings. Under Wine the driver reported its version, installed,
  verified, interpreted code and uninstalled. The macOS arm64 cross-link
  warned about the absent Apple SDK. The macOS executable was not run.
  Neither cross-build has native OS validation.

The [roadmap](OPTIMIZATION_PLAN.md#dev4-findings-and-carryover) keeps
streaming library work, concurrent scheduling, deployment and independent
competitive validation in dev.5 through dev.8.
