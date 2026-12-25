# tep 0.9.0-dev.3 · Native execution

[Interactive dashboard](../../benchmarks/v09/reports/linux-x64-dev3/index.html) · [Every comparison and regression](../../benchmarks/v09/reports/linux-x64-dev3/REPORT.md) · [86 workload investigations](../../benchmarks/v09/reports/linux-x64-dev3/WORKLOADS.md) · [Reproduction](../../benchmarks/v09/dev3/README.md)

**Development checkpoint, 25 December 2026.** The largest repeatable
improvements came from doing less work in checked range loops and
ownership transfers. On this Intel Linux host, the ordinary 4,096-element
vector add went from 9.493 to 6.457 µs portable and 8.881 to 4.093 µs
native. It beat the fastest tested control at each size and profile.
Most workloads still trail at least one competitor.

## Competition

A row is one kernel, size and target profile. There are 86 kernels at
N, 2N and 4N for each of two profiles. The [CSV](../../benchmarks/v09/results/linux-x64-dev3/measurements.csv)
and [all trials](../../benchmarks/v09/results/linux-x64-dev3/raw.json.gz)
retain the individual comparisons and both directions of change.

| Rival | Portable W/L/? | Native W/L/? | Total wins | Total losses | Inconclusive |
|---|---:|---:|---:|---:|---:|
| GCC C | 44 / 169 / 45 | 45 / 159 / 54 | 89 | 328 | 99 |
| Clang C | 29 / 162 / 67 | 30 / 153 / 75 | 59 | 315 | 142 |
| Faster C | 25 / 181 / 52 | 27 / 175 / 56 | 52 | 356 | 108 |
| Rust | 41 / 154 / 63 | 44 / 141 / 73 | 85 | 295 | 136 |
| Fastest of all three | 15 / 194 / 49 | 16 / 191 / 51 | **31** | **385** | **100** |
| tep 0.8 | 144 / 6 / 108 | 150 / 6 / 102 | 294 | 12 | 210 |
| tep dev.1 | 102 / 16 / 140 | 108 / 7 / 143 | 210 | 23 | 283 |
| tep dev.2 | 102 / 15 / 141 | 109 / 7 / 142 | **211** | **22** | **283** |

The 385 losses break down into **269 C leads** and **116 Rust leads**
by fastest observed rival. C and Rust can be indistinguishable from
each other. All 516 primary comparisons were available. A separate
cross-tabulation gives 31 wins against both languages, 21 against C
alone and 54 against Rust alone. The other comparison in a single-language
win can be unresolved. These categories overlap the loss and inconclusive
counts in the table. Of the 31 wins, 12 were on idiomatic implementations
and 19 on matched algorithms. None were in the explicitly optimized class.

### Representative medians in microseconds

| Build, workload | N | dev.2 | dev.3 | GCC | Clang | Rust | vs dev.2 | Fastest rival / dev.3, interval |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Portable vector add | 4,096 | 9.493 | 6.457 | 6.825 | 6.949 | 6.936 | 1.47× | 1.057× [1.036, 1.078] |
| Native vector add | 4,096 | 8.881 | 4.093 | 6.677 | 4.657 | 4.666 | 2.17× | 1.138× [1.126, 1.145] |
| Portable dot product | 4,096 | 8.789 | 5.804 | 6.111 | 6.240 | 6.209 | 1.51× | 1.053× [1.047, 1.064] |
| Native dot product | 4,096 | 8.235 | 3.552 | 6.050 | 4.018 | 4.025 | 2.32× | 1.131× [1.118, 1.138] |
| Portable integer reduction | 32,768 | 17.454 | 8.388 | 12.693 | 12.209 | 12.090 | 2.08× | 1.441× [1.398, 1.473] |
| Native integer reduction | 32,768 | 17.680 | 3.326 | 15.887 | 4.816 | 4.756 | 5.32× | 1.430× [1.381, 1.495] |
| Portable matrix multiply | 16 | 3.781 | 1.387 | 1.668 | 1.391 | 2.105 | 2.73× | 1.003× [0.961, 1.037] |
| Portable binary search | 4,096 | 2.917 | 1.007 | 1.399 | 0.963 | 1.161 | 2.90× | 0.956× [0.916, 0.986] |
| Portable heapsort | 1,024 | 37.995 | 30.874 | 30.248 | 20.259 | 20.362 | 1.23× | 0.656× [0.634, 0.671] |
| Portable sequential read | 4,096 | 48.234 | 47.343 | 16.370 | 43.218 | 43.323 | 1.02× | 0.346× [0.338, 0.352] |

The matrix size is a side length. Costs include construction, computation,
consumption and destruction. Vector-add p95/p99 batch averages were
7.340/7.716 µs portable and 4.721/4.899 µs native. The two measured
throughputs are about 155k and 244k complete calls per second. Short
batch tails have limited resolution. See the [isolated slice study](CODEGEN.md#prepared-data-and-ownership)
for separate preparation and warm-cache versus 64 MiB measurements.

## What changed

1. [Guarded loop versions](LLVM_OPTIMIZATIONS.md) use typed MIR and
   non-trapping range, index and capacity tests before eligible hot
   loops. The original path reports the first failure. A prefix bound
   admits widened integer reductions. An exact induction can carry
   one product and a small pure helper can contribute to a proof.
2. Local vector pushes can keep their header in registers. Direct
   initialization, single-copy buffer clones and a checked reserve/copy
   summary avoid repeated runtime calls. Pop and removal transfer
   ownership directly. Ordered removal uses overlap-safe movement.
3. [Native modes](MODES.md) expose O2/O3, explicit CPU selection,
   ThinLTO, full LTO and PGO under documented constraints. A compatible
   GNU/Linux development link can reuse Clang's validated link plan.
   The portable O3 release default and strict arithmetic remain in place.

The [machine-code study](CODEGEN.md) shows why more static code can mean
less work. At N=4,096 portable add retired 173,337 → 66,839 instructions
and used 35,710 → 24,095 cycles. Native add retired 157,838 → 24,626.
Most of the savings were in creating the inputs. The add loop already
used packed arithmetic. Matrix multiply and binary search removed enough
work to more than double speed, yet the former was inconclusive and
Clang still led the latter at the displayed size.

### Independent confirmations and rejected changes

- In the [five-placement test](../../benchmarks/v09/results/linux-x64-dev3/placements.json.gz)
  with 60 varied seeds, every portable N=4,096 add median was between
  6.640 and 6.790 µs, versus 7.027–7.064 for GCC. Dot product and
  generated integer reduction also led across placements at their base
  sizes. This checks sensitivity to addresses and data on one machine.
- [Ownership confirmation](../../benchmarks/v09/dev3/removal/RESULTS.md)
  measured a portable 4,096-item fill and truncate at 10.801 → 0.635 µs
  and a fill and weighted pop drain at 14.364 → 2.875 µs. Both include
  the faster initialization. Creating 1,024 eight-word vector literals
  took 45.202 → 6.417 µs. Controlled ablations isolate the component
  changes. Constructing a String from a borrowed span had a much smaller
  benefit and the portable comparison remained unresolved.
- The [first candidate](../../benchmarks/v09/reports/linux-x64-dev3/FIRST.md)
  copied headers even on borrowed receivers. One previously inlined
  extension became a call per fragment. Portable UTF-8 validation for
  4,096 fragments worsened from 45.61 to 59.77 µs. Restricting header
  promotion to local vector pushes restored inlining. A separate test
  of a capacity check on explicit reserve was slower and was discarded.
  Combining the local change with exact reserved-copy recognition gave
  **45.67 → 40.60 µs** against the remeasured baseline. GCC still took
  17.55 µs. At 1,024 fragments the new portable median stayed between
  10.29 and 10.51 µs across [five placements](../../benchmarks/v09/results/linux-x64-dev3/text-layout.json.gz),
  below every dev.2 placement.
- The [stage log](CODEGEN.md#repeated-experiments) covers narrowing,
  loop unswitching and the extra induction. An alternative Option tag
  assembly lowered retired instructions but failed to improve time
  reliably. Aggressive alias metadata, forced devirtualization and
  relaxed floating-point transformations lacked the required proofs.

## Regressions and remaining gaps

Every main result has a [ledger entry](../../benchmarks/v09/reports/linux-x64-dev3/REPORT.md).
The 15 portable time regressions against dev.2 were hash set and CSV
round trip at all three sizes, two each for hash map lookup, ordered
map and Option/Result, and one each for ordered set, 256 KiB allocation
and interpolation. Native regressions were all three sizes for 256 KiB
allocation and interpolation plus one Mandelbrot size. The native
Mandelbrot difference was below 1% and has no independent confirmation.
The 12 losses to 0.8 include six Option/Result cases, three interpolation
cases, two ordered map cases and one sort/dedup case.

The following measurements guide further work. Individual causes remain
uncertain where the evidence consists only of counters.

- **Code placement.** A 144-byte relocation reversed the portable
  heapsort ordering against dev.2. Across placements, dev.2 medians
  covered 28.02–35.46 µs and dev.3 covered 28.49–35.19 µs. Treat
  the apparent original-link win as fragile. The first stored iterator
  also slowed with practically unchanged work. The final portable
  placements overlap the dev.2 range. Short loops need independent
  confirmation before a claim about sub-percent gains.
- **Access patterns.** Sixteen sequential scans have a partial
  1.78 µs traffic budget. The loop still dispatches among direct,
  indirect and dependent access and computes checked offsets. A
  discarded specialization improved the first at the expense of the
  second. Pointer chasing is constrained by serial loads. At 2,048
  indices it took 49.48 µs versus 49.32 for Clang, unresolved.
- **Collections.** At 1,024 elements the portable binary heap improved
  from 51.78 to 46.60 µs but Rust used 22.17 and retired 164k versus
  tep's 378k instructions. Portable sort/dedup timing against dev.2 was
  inconclusive despite fewer instructions. Rust completed it in 8.97 µs.
  Test pivot behavior and branch costs separately from vector extraction.
- **Parsing and services.** At N=256 portable decimal parsing used no
  wrapped allocations but about 4× Rust's instructions. At N=128 CSV
  round trip requested 649 more allocations than GCC. At N=32 HTTP
  parsing requested 736 more. Compare borrowed fields and streaming
  with exact invalid input behavior. The 512-yield executor made 517
  allocation requests and took 200.83 µs versus 1.13 µs in the simpler
  C queue. Waking, cancellation and the higher-level API matter here.

## Footprint and builds

Wrapped request counts and requested bytes matched dev.2 for all 516
cases. Vector add still used two allocations totaling 65,536 B. That
comparison omits allocations made internally by shared libraries.
The median of per-case median peak RSS in KiB was 2,384 → 2,390 for
portable compute, 2,440 → 2,440 for library and 2,812 → 2,812 for
systems. The native figures were 2,388 → 2,394, 2,444 → 2,440 and
2,807 → 2,811. These small changes include loader and process noise.

| Group | Portable stripped bytes, dev.2 → dev.3 | Native stripped bytes | Portable build ms | Native build ms |
|---|---:|---:|---:|---:|
| Compute | 47,432 → 51,520 | 51,528 → 55,616 | 1,870 → 1,800 | 1,913 → 1,870 |
| Library | 92,512 → 92,504 | 96,592 → 92,488 | 2,921 → 2,460 | 2,504 → 2,559 |
| Systems | 150,824 → 150,816 | 150,824 → 150,816 | 5,684 → 5,240 | 6,209 → 5,455 |

Each group is one linked executable. A 4,088-byte increase on compute
is repeated across all of its rows in the ledger. Build columns are
single observations including release IR, verification, runtime object
and link work. Use the dedicated [60-round development study](MODES.md#timed-builds-and-compiler-latency)
for build-speed conclusions.

| Task, ms | Published dev.2 | Remeasured dev.2 | Distribution dev.3 |
|---|---:|---:|---:|
| Semantic check | 6.18 | 7.025 | 7.083 |
| Ownership recheck | 0.58 | 0.589 | 0.595 |
| Standalone hello, fresh | 45.88 | 45.105 | 35.361 |
| Hello project, fresh | — | 45.024 | 35.438 |
| Unchanged project | 2.79 | 2.570 | 2.678 |
| Private edit | 48.01 | 46.044 | 36.525 |
| LSP diagnostic | 2.02 | 1.958 | 1.969 |
| REPL expression | 0.90 | 0.917 | 0.906 |

Six of seven median budgets passed. The private edit improved by 9.52 ms
but missed 30 ms by 6.53 ms. The first unchanged build after a fresh
build regressed by 108 µs. The 4.7% ownership slowdown measured in
the earlier IR study probe was unresolved in the new 60-round run.
See [all rounds and uncertainty](MODES.md#timed-builds-and-compiler-latency).

## Optional modes and complete programs

The [supplement](../../benchmarks/v09/reports/linux-x64-dev3/SUPPLEMENT.md)
uses the original five-way harness, the 0.8 historical reference and
a separate interval calculation. These 103 rows are outside the main
competition. The seven portable tuning kernels had 60 rounds per
compiler under O3, O2, full LTO and PGO. PGO trained on seed 211 and
evaluated on 913. The kernel and runtime received the extra optimization,
with the observer outside that boundary. For the
[best of four modes](../../benchmarks/v09/reports/linux-x64-dev3/SUPPLEMENT.md#best-observed-portable-settings),
intervals cover all 16 current implementation and mode medians per
kernel. Each compiler selects its own minimum.

- tep led in vector add (PGO, 6.593 µs), dot product (O3, 5.911 µs)
  and integer reduction (LTO, 8.160 µs). GCC's best add used LTO and
  took 6.973 µs. Rust's best reduction used O2 and took 11.962 µs.
- Clang had the lowest medians for both matrix variants and binary
  search. Rust led heapsort on the observed medians, with GCC and
  Clang included in the same comparison. The fastest tep heapsort
  used O2 at 23.675 µs versus Rust PGO at 19.679 µs. This varies with
  placement. These results support keeping expensive modes optional.
- The nine deployment rows used 60 trials each. Two favored tep, two
  favored C and five were inconclusive. They used an earlier build and
  are exploratory. Emulated hardware contributed no performance numbers.

The 66 application comparisons used the distribution compiler, direct
release builds for portable applications and verified IR for native tuning.
Each had 20 randomized trials. **No application beat the fastest rival
with a conclusive interval.** C had 19 leads, Rust 28 and seven comparisons
were unresolved. Twelve lacked controls for `mtproc` and `taskapi_sqlite`.
At N=1,024 portable jsonfmt took 1.674 ms versus 0.790 ms for Clang.
At N=8,192 portable wordfreq took 4.556 ms versus Rust's 1.936 ms.
Both include process startup. Profile field ownership, string construction,
map probes and formatting separately before assigning each gap to code
generation. Programs using different libraries can expose other costs.

## Placement and input sensitivity

The [9,000 extra processes](../../benchmarks/v09/results/linux-x64-dev3/regressions.json.gz)
compare the frozen reference, the first reserve experiment and the revised
candidate at five placements. Each cell shows the median of five placement
medians in µs. Each placement had 60 randomized trials. These are diagnostic
summaries of specific layouts, with correlated shifts at several offsets.

| Case | Portable dev.2 | First | Revised | Native dev.2 | First | Revised |
|---|---:|---:|---:|---:|---:|---:|
| Hash set, 2,048 | 29.906 | 26.310 | 50.329 | 28.587 | 32.667 | 25.193 |
| Same, 60 seeds | 29.154 | 25.954 | 48.852 | 27.745 | 31.558 | 25.077 |
| CSV round trip, 512 | 146.207 | 148.066 | 157.789 | 156.241 | 149.203 | 152.026 |
| Hash map lookup, 2,048 | 26.184 | 26.684 | 27.301 | 26.706 | 30.818 | 26.841 |
| Option/Result, 16,384 | 22.736 | 23.857 | 23.200 | 24.881 | 23.517 | 23.491 |

With 32 calls per batch the original portable hash set link took 29.18 µs
on dev.2 and 50.33 µs on dev.3. Adding 144 bytes reversed the ranking
to 51.89 versus 32.40 µs. Branch misses changed from 640 to 2,445
on dev.2 and 2,321 to 767 on dev.3. The difference in retired instructions
between builds was one per call. The [linked loops](CODEGEN.md#hash-table-regression)
explain why the slowdown deserves a second CPU and a branch-level study.
Four of five placements lost on portable, including the varied-seed run.
Choosing an alignment that wins on this one host risks moving the loss to
other programs. Portable CSV and hash map lookup also warrant investigation.
The revised hash map was slower at every matched offset.

## Method and provenance

On an Intel Core i5-13420H running Artix Linux x86-64 the lab used
GCC 16.2.1, Clang 23.1.7 and rustc 1.100.1. CPU 4 handled single-core
groups. The systems group could use 4, 0, 2 and 6. Dynamic frequency,
the powersave governor and other desktop work limit precision. After-row
readings ranged from 47 to 64 °C and 400 to 3,801 MHz. The [protocol](../../benchmarks/v09/dev3/README.md#measurement-contract)
details initial calls, two warmups, monotonic batches, CPU affinity and
hardware events. Four user-mode counters on the calling thread exclude
kernel and worker-thread costs. Logical bytes per second and llvm-mca
estimates have separate labels. No DRAM controller measurement is available.

Each main comparison used 60 rounds per implementation with a shuffled
order (seed 90317), independent processes, a fixed input (913) and a
consumed checksum. Variable seeds were used in separate oracles and
confirmations. The 20th and 41st ordered observations bound each
median, with at least 95% joint coverage across seven implementations
per row under independent stationary sampling. The fastest control is
selected using minima at both interval endpoints. There is no correction
across all 516 rows. The main study cannot establish a 0.1% gain.

The dev.2 source tree was uncommitted on top of dev.1. A read-only
snapshot with a SHA-256 manifest and compiler preceded any edits.
The [control instructions](../../benchmarks/v09/dev3/README.md#rebuild-isolated-controls)
include the reconstruction patch. The 0.8 and dev.1 trees and earlier
reports remain separate. The [reproduction guide](../../benchmarks/v09/dev3/STUDIES.md)
describes the two additional candidate patches.

| Stage | Driver SHA-256 |
|---|---|
| Frozen dev.2 | `f0fcd0e01d5eb7029f38ccfa93c6c6c23fc685b9cd65af4bacb6e590a54f39e8` |
| First reserve experiment | `1655c4f1cc2175283fcbb8117cd1129190924b96c556be7a8f8a96ccbf6b44a2` |
| Revised IR study | `00aa7219ea94fb9e3159db270f1cbe0c98cb43322d09be8832396bac8c6bfc5e` |
| Linux distribution | `83adde7a0e6b0e7b5cdc0996b0661bf40043a7e56d90b842d4b4af42a1f0608d` |

After the reserve revision all 28 compute executables, including the
allocation links, matched exactly. The table retains those 83,160
samples. The remaining 318 comparisons were rerun across all seven
compilers for 133,560 new samples. The combined 216,720 trials measure
verified IR compiled with common Clang settings. The distribution
driver emitted exactly the same six IR files. Its direct host release
object path changed to enable optimized loops with DWARF. This is a
separate [code generation check](CODEGEN.md#host-objects-with-source-locations).

### Direct release objects

In the [driver confirmation](../../benchmarks/v09/results/linux-x64-dev3/driver.json.gz)
the same harness linked each direct object and used a 2 ms target
batch with 60 fresh processes for each of six implementations. The
exported build and dev.2 use the original sweep links. The direct
object uses the distribution driver with source locations, and the
same observer and runtime as the exported build. Across these 16 cases
the two dev.3 medians differed by less than 0.9%. This does not establish
equivalence on other inputs. The final column uses the main study's
conservative interval rule with six participants. Times are in µs.

| Case | N | dev.2 | Exported | Direct | GCC | Clang | Rust | Fastest rival / direct |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
|portable vector_add|4096|9.565|6.478|6.463|6.841|6.945|6.947|[1.041, 1.081]|
|portable dot_product|4096|8.804|5.834|5.855|6.150|6.261|6.269|[1.036, 1.063]|
|portable matrix_multiply|16|3.697|1.386|1.378|1.677|1.393|2.102|[0.996, 1.022]|
|portable integer_reduction|32768|17.552|8.500|8.436|12.762|12.271|11.962|[1.386, 1.447]|
|portable binary_search|4096|2.926|0.996|0.991|1.401|0.962|1.172|[0.945, 0.997]|
|portable vec_owned|8192|10.279|9.606|9.685|7.661|8.270|7.597|[0.765, 0.802]|
|portable binary_heap|1024|48.343|43.066|42.787|26.982|24.446|21.667|[0.492, 0.512]|
|portable utf8_validate|1024|11.656|10.171|10.176|4.488|5.914|8.423|[0.434, 0.445]|
|native vector_add|4096|8.879|4.099|4.114|6.683|4.655|4.687|[1.124, 1.147]|
|native dot_product|4096|8.256|3.562|3.571|6.099|4.046|4.040|[1.105, 1.151]|
|native matrix_multiply|16|3.622|1.487|1.474|1.996|1.507|2.210|[1.009, 1.049]|
|native integer_reduction|32768|17.692|3.360|3.356|16.031|4.733|4.763|[1.380, 1.425]|
|native binary_search|4096|2.904|1.187|1.189|1.241|1.067|1.201|[0.888, 0.918]|
|native vec_owned|8192|10.257|9.313|9.262|7.738|7.673|7.660|[0.814, 0.838]|
|native binary_heap|1024|52.238|42.014|42.243|23.761|23.892|20.956|[0.487, 0.504]|
|native utf8_validate|1024|11.363|10.178|10.260|4.733|5.524|8.006|[0.454, 0.467]|

## Validation

[Reproduction commands](../project/validation.md#reproducing-the-09-performance-checkpoint)
and [standalone studies](../../benchmarks/v09/dev3/STUDIES.md) cover the
following checks on the Linux host. The [run record](../../benchmarks/v09/results/linux-x64-dev3/validation.json)
includes the failed attempts and repeats.

| Scope | Evidence |
|---|---|
| Workspace | 289 tests passed in each of debug and release with none ignored, including invalid programs, moves, borrow and lifetime diagnostics, destructor order, C ABI, packages, native options, profile generation and use. Formatting and Clippy with profiling enabled. |
| Differential | 63 examples compared on the VM and both native profiles, 100 seeded move and branch cases, 573 decimal cases per runtime and 128 Unicode cases. [83 valid and 24 rejected edits](../../benchmarks/v09/results/linux-x64-dev3/edits.json.gz) compared diagnostics, clean and incremental products, repeat builds and source line information. |
| Loops | [495 loop cases and 288 bulk copies](../../benchmarks/v09/results/linux-x64-dev3/loops-driver.json) compared against dev.2 and an independent model. Included 239 forced allocation failures, checked overflow, invalid shifts, division by zero, invalid indices and first panic locations. |
| Prepared data | 106 integer and 318 strict floating-point checks for each combination of dev.2 or dev.3 and portable or native in the [prepared driver](../../benchmarks/v09/dev3/reduction/run.py), with short tails, different alignment offsets, overlapping shared views, signed zero, subnormals, infinities and NaNs. |
| Kernel correctness | 14,448 varied-input checks for the main comparison and 2,064 more on direct release objects. Timed processes also verify their output. Verified LLVM IR and host DWARF. |
| Instrumented runs | 2,580 kernel oracle checks under ASan and leak detection with UBSan on C. Runtime tests included allocation failures. 32 concurrency programs ran in both native profiles, IR verification, ASan/UBSan and TSan, with three link checks. |
| Programs and tools | All 15 application packages passed in development, release and sanitizer runs. GDB inspected an application value. Tested the editor, templates, book, local packages, playground, Node, browser, dashboard, installation and removal. |
| Target matrix | IR verification and object generation for all 17 targets including the guarded sum. Tested Wasm browser imports and SIMD, WASI, Linux C integration and four emulated Linux guests (AArch64, i686, RISC-V and ARMv7). Booted the freestanding kernel and Cortex-M, AArch64 and RISC-V board examples under QEMU. |

During concurrent validation the debug removal fixture hit Linux
`ETXTBSY` while launching a copied executable. Its test helper now
serializes compile and run within that process so another fork cannot
inherit the writer during the copy. The complete debug workspace and
the release fixture passed on repeat.
A browser run observed the initial Ready state instead of Exit 0. Three
consecutive isolated reruns passed with the original assertions. The cause
of that transient browser failure is unresolved. The first Windows
cross-build overlapped an emitter API change. Rebuilding from the
consistent source passed.

Windows x64 GNU and macOS Arm64 compilers were cross-linked on Linux.
Wine ran the Windows version, check, interpreter, versioned toolchain
installation, verification and removal. The macOS link warned about a
missing SDK. Neither package was executed on its native OS. The packaged
editor integration ran before the last host-object change. These are
bounded tests, with no exhaustive translation proof or safety certification.

## Priorities for dev.4

1. Isolate allocations per yield, task creation and cancellation. Try
   storing a proven stationary child in its parent and preserve every wake
   and destruction event. Compare memory use as well as throughput.
2. Profile application field copies, CSV and JSON parsing, hash table probes
   and formatting. Test borrowed or streaming representations against
   malformed input, failed allocations and the existing public contracts.
3. Repeat the hash set and heap experiments on another CPU. Examine branch
   history, stack traffic and data layout separately. Avoid choosing text
   offsets by benchmark score. Extend proof coverage only where code size
   and the remaining control flow support it.
4. Investigate the 6.53 ms private edit gap and first receipt hit. Test
   object reuse with source maps, specialization and dependency changes
   before changing defaults. Keep all previous baselines and measure
   physical ARM and other deployment hosts separately.

The [optimization plan](OPTIMIZATION_PLAN.md) gives the source locations
and follow-up experiments.
