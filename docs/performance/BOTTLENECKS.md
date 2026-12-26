# Where the time goes

Use [dev.5](DEV5.md) for the latest comparisons and the
[opportunity inventory](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md#competitive-gaps-by-kernel)
for every kernel. The [algorithm ledger](ALGORITHMS.md) explains why the
old short-float estimate no longer describes the dev.4 baseline and which
parts of the formatted-string, collection and application costs remain.

The historical measurements below remain available for comparison.
See the [dev.4 follow-up](DEV4.md) and [memory study](MEMORY.md)
for the newer async, parsing and collection measurements.

[Measurements](RESULTS.md) · [Experiments and risks](OPTIMIZATION_PLAN.md)

The measurements below are portable base-size medians unless a profile
or repeat is named. Timings include the full unit defined by the
[methodology](METHODOLOGY.md). A difference between two programs bounds
the practical opportunity on this input. It cannot assign all the time
to one instruction, data structure or system call.

## Physical work and headroom

The machine copied 64 MiB at 29.55 GB/s counting one read and one write.
For hot data the illustrative model uses 64 B/cycle at 4.6 GHz, or
294.4 GB/s. The latter is an optimistic assumption. Computation models
use favorable throughput or dependence latencies. The last column divides
observed time by the **partial** budget. It measures work left to explain.
Most estimates exclude setup, cache misses, checksums and destruction.
They are not speedup forecasts.

| Workload | Work priced by model | Estimate | Measured tep | Ratio |
|---|---|---:|---:|---:|
| Vector add, 4096 doubles | Ordered checksum, one dependent add/cycle | 0.89 µs | 9.91 µs | 11.1× |
| Dot, 4096 doubles | Ordered sum at one add/cycle | 0.89 µs | 8.88 µs | 10.0× |
| Matrix side 16 | 8192 scalar operations at 8/cycle | 0.22 µs | 3.79 µs | 17.2× |
| Transposed matrix, same side | Same arithmetic, before transpose work | 0.22 µs | 1.62 µs | 7.4× |
| Sequential access | 16 scans of 4096 words, hot | 1.78 µs | 49.52 µs | 27.8× |
| Eight copies, 64 KiB each | 1 MiB hot read/write | 3.56 µs | 11.75 µs | 3.3× |
| Growing vector | 8192 words written and read, hot | 0.45 µs | 11.14 µs | 24.8× |
| Insert and lookup | Initialize 2048 slots of 32 B, hot | 0.22 µs | 11.45 µs | 52× |
| Short decimals | 256 values at an ideal one per cycle | 0.056 µs | 16.33 µs | 292× |
| Uncontended mutex | 2048 lock/unlock pairs at one cycle per operation | 0.89 µs | 35.84 µs | 40× |
| Parallel reduction, four workers | 1 MiB at measured single-thread streaming rate | 35.5 µs | 156.69 µs | 4.4× |
| File round trip | Two 32 KiB transfers at measured streaming rate | 2.22 µs | 88.79 µs | 40× |
| TCP loopback | Eight echoes, four data transitions each at assumed 100 ns | 3.2 µs | 48.77 µs | 15.2× |
| Offline dependency tree, 16 helpers | 55 file operations at an assumed 0.5 µs each | 27.5 µs | 2101 µs | 76× |
| LSP edit | Two assumed 1 µs transport handoffs | 2 µs | 44,029 µs | 22,015× |

The streaming model would give 35.5 µs for the repeated copies, **longer**
than observed. Their working set is cache resident. Multiple cores can
also exceed the single-thread rate. Likewise pipe time says little about
semantic analysis. For those rows, the practical controls and phase
measurements below are more useful than the optimistic ratios.
Additional models cover [algorithms and memory](../../benchmarks/v09/profiling/compute.md),
[collections](../../benchmarks/v09/profiling/library.md),
[worker and system costs](../../benchmarks/v09/profiling/systems.md),
[editor protocols](../../benchmarks/v09/profiling/editor.md) and
[deployment](../../benchmarks/v09/profiling/deployment.md).

## Compiler and cache

- At 256, 512 and 1024 records the new ownership recheck takes 1.63,
  3.32 and 7.01 ms. The old path took 8.71, 31.56 and 119.27 ms.
  This local-path stress case moved from roughly fourfold to roughly
  twofold cost at each doubling. It says little about heavily aliased
  projections or a dense control-flow graph. The remaining hot structures
  are ordered liveness maps, per-program-point copies and their teardown.
- At 1024, lexing takes 1.02 ms, parsing 0.59 ms, collection 7.63 ms,
  complete checking 50.76 ms and IR generation 11.85 ms. At 256,
  checking already costs 44.45 ms. The fixed work is worth investigating
  first. `compiler/tep_compiler/src/check/mod.rs` checks prelude bodies
  before filtering reachable helpers and rechecks concrete instances.
  Correct invalidation must include target, features, imports and spans.
- A 44.03 ms LSP edit and 41.69 ms REPL response are close to the cost
  of checking a small module. An unchanged build still costs 11.54 ms
  versus 99.56 ms for a fresh output directory and 99.83 ms after a
  private edit. The driver computes compiler, runtime, configuration,
  graph and Clang identity. Profile those lookups before designing
  persistent state. The 13.43 ms object and 26.14 ms link controls
  isolate expensive external process boundaries.

## Generated code

Inspect [diagnostics](../../benchmarks/v09/results/diagnostics.json)
and rerun `profiling/inspect_build.py` against the portable objects.
The retained optimized IR and Intel-syntax disassembly permit inspection
without adding compiler flags to timed runs.

| Compute module, static observations | 0.8 | 0.9 | Clang C | Rust |
|---|---:|---:|---:|---:|
| LLVM alloca sites | 50 | 34 | 1 | 7 |
| Call sites, including intrinsics and failure paths | 589 | 572 | 213 | 405 |
| Generic append / reserve sites | 18 / 0 | 0 / 17 | — | — |
| Packed two-lane double additions | 2 | 2 | 2 | 2 |
| Vectorized / explicit loop-not-vectorized remarks | 1 / 49 | 1 / 49 | 36 / 44 | unavailable |

Static sites count IR text, including cold and inlined helper code. They
are distinct from retired instructions or source loops. Both tep modules
retain 127 arithmetic overflow intrinsic call sites and 258 panic sites.
Clang's diagnostics identify hidden loop trip counts, calls, reductions
and early exits with writes. C source arithmetic stays within a proven
benchmark domain. The compiler must also preserve tep behavior outside
that domain. No unconditional noalias, no-wrap or fast-math promises
are justified.

For 4096-element vector addition, tep retired about 173,334 user-mode
instructions per invocation, down from 664,856. Clang C retired 70,760,
GCC 107,080 and Rust 70,799. All five builds requested two allocations.
The remaining construction loops still test capacity and guard arithmetic.
GCC took 6.90 µs against tep's 9.91 µs. Matrix traversal also matters.
The transposed variant took 1.62 µs against 3.79 µs, including preparing
the transposed input. GCC still took 1.32 µs on the transposed version.
The explicit four-lane recurrence lost to Rust even at the base input.
Inspect lane extraction, shuffle order and register spills before
widening the vector abstraction.

## Allocation and data structure costs

At N = 8192, vector growth dropped from 723,187 to 248,328 retired
instructions. The 14 direct allocations remained. GCC required 169,537
instructions and 11 allocations. Hash insertion and lookup fell from
347,759 to 172,298 instructions and from 113 to 39 branch misses.
GCC still required only 89,145 instructions, while Rust's randomized
hash choice took 19.66 µs against tep's 11.45 µs. Initialization,
slot size and probing are separate hypotheses. The sorted tree, deque,
deduplication and binary heap workloads exercise distinct paths.

The measured stack distance at the histogram observer was 272 bytes for
both tep versions, 352 for Clang and Rust, and 384 for GCC. The histogram
itself occupies 256 bytes. At 2048 churned blocks the glibc snapshot had
148,816 free bytes outside the top chunk in every implementation. The
arena sizes were 1,536,000 bytes for tep and Rust and 1,503,232 for C.
The same single snapshot does not explain long-lived fragmentation.

A 256-number parse no longer requests 256 temporary heap buffers, but
still takes 16.33 µs against Rust's 2.99 µs and GCC's 10.85 µs. The
runtime still copies, selects a C locale and calls the platform converter.
The typed JSON round trip requests 536 allocations for 128 values and
takes 24.91 µs. Rust's domain-specific control requests 23 and takes
4.16 µs. A retained win also has room for improvement. Formatting 256
records at seed 913 takes 11.57 µs versus Rust's 12.84 µs, yet tep
requests 778 allocations against 256 in Rust and zero direct requests
in C. Stream literals and numbers into a pre-sized destination, subject
to preserving observable output and failure behavior.

## Scheduling, I/O and deployment

`future_poll` at 512 yields takes 101.69 µs versus 0.65 µs for the GCC
queue and 17.40 µs for Rust. The implementations request 517, one and
five allocations respectively. `runtime/async.inc` allocates a state
for each yield, wakes the current waker and uses a bounded queue drain
to prevent starvation. The specialized controls do not implement tep's
general reactor. The 128-task spawn case requests 902 allocations and
takes 137.66 µs. A pool batch of 64 jobs requests 268 and takes 94.87 µs.
The four-worker sum drops from 298.29 µs at one worker to 156.69 µs,
with little improvement over 163.75 µs at two. Creation, generation
and shutdown remain in the interval.

Buffered lines take 129.11 µs with 525 direct requests against GCC's
63.23 µs. The reader examines one byte per iteration. HTTP parsing
takes 46.18 µs and 736 requests for 32 owned messages against 7.17 µs
and zero direct requests for the GCC borrowed-header control. These
measure different implementation choices. Loopback and SQLite timings
also include substantial common costs. The in-memory SQL workload took
85.76 µs versus 80.14 µs for Rust.

The empty process takes 381 µs versus GCC's 328 µs. The tep executable
names libm, libc and the interpreter in its dynamic dependencies. The
C controls name libc. The argument-capture program is 18,656 bytes
stripped against 14,512 for GCC. The freestanding tep image is 8,704
bytes stripped against 4,528 for Clang. For these small programs test
section retention, page alignment and required imports separately. The
0.9 browser module is 1,106 bytes stripped against 470 for Clang and
471 for Rust. It includes checked arithmetic, ABI imports and panic
paths. Compare their retained bytes before changing linker policy.

## Reproducing the adverse results

The hot `tep.sift` loop has the same relative instruction sequence in
both portable binaries. Its address moved from 0x2970 to 0x2a00.
The 1024-element heap sort retired fewer instructions (361,772 → 300,332)
but incurred more branch misses (1,532 → 2,636). In the 60-round varied
seed test the ratio of old to current median was 0.845 at 1024, 0.964 at
2048 and 1.041 at 4096. The slowdown is size dependent.

The [layout experiment](../../benchmarks/v09/results/layout.json.gz)
relinked each existing object with a separate unused text section before
the kernel. The following values are medians in µs, each with 20 interleaved
fresh processes and equal batch counts. The padding never executes.
The unmodified link remains the primary result.

| Original object, base N | Original | +64 B | +144 B | +256 B | +512 B |
|---|---:|---:|---:|---:|---:|
| Portable 0.8 heapsort | 27.17 | 26.34 | 34.55 | 27.64 | 27.12 |
| Portable 0.9 heapsort | 32.16 | 32.27 | 24.47 | 32.28 | 32.26 |
| Portable 0.8 sort and dedup | 18.65 | 18.82 | 22.83 | 18.48 | 18.49 |
| Portable 0.9 sort and dedup | 20.28 | 20.50 | 15.42 | 20.52 | 20.61 |
| Native 0.8 binary heap | 47.74 | 47.14 | 52.86 | 47.15 | 47.22 |
| Native 0.9 binary heap | 50.24 | 51.09 | 43.78 | 50.70 | 50.51 |
| Native 0.8 Option and Result | 10.70 | 10.83 | 11.88 | 10.69 | 10.71 |
| Native 0.9 Option and Result | 11.96 | 12.03 | 11.32 | 12.03 | 12.07 |

Moving the same 0.9 heapsort code by 144 bytes changed its branch misses from
2,377 to 1,242 per call. The 0.8 movement changed them from 1,290 to
2,348. The native outcome case retired about 195,500 instructions for
both versions and responded to placement too. This establishes sensitivity
to layout on this CPU. It does not isolate a particular hardware predictor
or imply that padding programs is useful. Preserve all adverse rows.
Investigate eliminating unpredictable branches with safe selects and
compare the distribution over placements, sizes and independent hosts.

## Whole applications

The 4N portable file search scans 452,333 bytes. A single read at the
streaming reference would take 15.3 µs. The whole program fell from
2.64 to 1.45 ms, against Rust's 0.98 ms. Processing 209,322 CSV bytes
took 4.86 ms against 1.41 ms in Rust, with an illustrative 7.1 µs
single-scan budget. Even adding the empty process reference of 381 µs
leaves parsing, ownership, numeric conversion, output and file operations
to investigate. The CSV control does not retain the whole table.
At 4N the word counter spends 4.73 ms versus Rust's 1.90 ms, and
parallel statistics spends 3.83 ms versus 1.28 ms. Test borrowed lookup,
incremental statistics and contiguous parsing before adding workers.

For 256 requests, portable keep-alive took 61.96 µs per request in
aggregate versus 84.79 µs on fresh connections. Concurrent client setup,
thread scheduling and contention also matter. The two-client test took
101.42 µs per request in aggregate with a 489.6 µs individual p99.
Separating server execution from this client bottleneck requires an
independent load generator or a second machine.
