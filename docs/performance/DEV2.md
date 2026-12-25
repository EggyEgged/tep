# Compiler performance · 0.9.0-dev.2

[Offline dashboard](../../benchmarks/v09/reports/linux-x64-dev2/index.html) · [All comparisons](../../benchmarks/v09/reports/linux-x64-dev2/REPORT.md) · [CSV](../../benchmarks/v09/results/linux-x64-dev2/measurements.csv) · [Raw trials](../../benchmarks/v09/results/linux-x64-dev2/raw.json.gz) · [Reproduction](../../benchmarks/v09/dev2/README.md)

On the reference Linux laptop, the compiler reached five of seven latency
targets. Checking 1,024 records took 6.18 ms. A private edit in a development
project took 48.01 ms. The largest remaining small-build cost is the external
native toolchain. Results describe these programs, host and tool versions.

## Original baselines and repeated measurements

The 0.8 archive at `783eb31` and dev.1 at `dc2dc0a` remain unchanged.
The [original measurements](RESULTS.md) predate this study. The first
repeat ran before edits. The paired columns use new interleaved trials,
including both old compilers in every round. The speedup is the dev.1
median divided by the dev.2 median in those rounds. Times are in ms.
These are single-core release compiler measurements.

| Task | Published dev.1 | First repeat | 0.8 paired | dev.1 paired | dev.2 | Ratio [interval] |
|---|---:|---:|---:|---:|---:|---:|
| Semantic check, 256 | 44.45 | 45.25 | 65.70 | 42.72 | 2.51 | 17.00× [16.31, 18.76] |
| Semantic check, 1,024 | 50.76 | 51.86 | 180.29 | 51.55 | 6.18 | 8.35× [7.95, 8.65] |
| Ownership recheck, 1,024 | 7.01 | 7.43 | 120.43 | 7.26 | 0.58 | 12.45× [11.17, 13.25] |
| Fresh hello, release file | 99.56 | 99.39 | 114.25 | 98.77 | 46.82 | 2.11× [2.05, 2.18] |
| Unchanged receipt, release file | 11.54 | 11.86 | 11.49 | 11.48 | 2.61 | 4.40× [4.16, 4.57] |
| Message edit, release file | 99.83 | 100.21 | 113.74 | 98.99 | 46.86 | 2.11× [2.03, 2.16] |
| LSP edit to diagnostic | 44.03 | 45.16 | 57.55 | 43.79 | 2.02 | 21.70× [20.27, 22.78] |
| REPL expression | 41.69 | 42.07 | 57.11 | 41.97 | 0.90 | 46.52× [41.53, 48.62] |

The API check starts with parsed input, and ownership verification starts
with typed MIR. The complete fresh CLI check includes tokenization, parsing,
dispatch and teardown. The [optimization helper transcript](../../benchmarks/v09/results/linux-x64-dev2/progression.json.gz)
records a separate 20-run 1,024-record CLI comparison of **65.77 → 13.47 ms**
(4.88×, bootstrap 95% range 4.74–5.04). Its peak fell from 31.97 to 21.91
MiB. Both commands returned the same stdout. Separate execution and MIR
checks validate the computation.

| Target | Budget ms | Measured ms | Margin ms |
|---|---:|---:|---:|
| Complete semantic check, 1,024 | 10 | 6.18 | 3.82 under |
| Ownership recheck, 1,024 | 2 | 0.58 | 1.42 under |
| Unchanged hello project | 5 | 2.79 | 2.21 under |
| Development project private edit | 30 | 48.01 | 18.01 over |
| Small editor diagnostic | 10 | 2.02 | 7.98 under |
| Simple REPL expression | 5 | 0.90 | 4.10 under |
| Fresh hello development build | 40 | 45.88 | 5.88 over |

## What made small programs expensive

The dev.1 sample histogram covered 50 processes and 2,169 ticks. Of those,
806 could not be assigned to a main-executable symbol. Timed spans gave
a clearer attribution. In a dev.1 hello trace, semantic analysis took
43.815 ms. It spent 9.467 ms resolving declarations and 33.864 ms checking
246 prelude bodies. Those two intervals account for 98.9% of semantic time.
The user function needed 0.010 ms. Ownership alone took 25.589 ms inside
body processing. Repeating this work hid the difference between 256
and 1,024 user records.

The minimum useful work for a new source file is to validate its bytes
and declarations under the active configuration, check every required
body and materialize the reachable helpers. Fixed prelude work can be
validated when the toolchain is built. At the earlier measured streaming
rate of 29.55 GB/s, reading 62,290 bytes once would take about 2.1 µs.
This is a bandwidth reference, far below a real compiler's instruction,
allocation and dependency costs. A fresh executable additionally requires
machine code, compatible startup and runtime objects, symbol resolution,
debug information and safe publication. A receipt hit still has to
validate its inputs and the artifact it returns.

### Experiments and decisions

The [progression data](../../benchmarks/v09/results/linux-x64-dev2/progression.json.gz)
contains the first reproduction, intermediate traces and pairwise timings.
The exploratory driver builds used release optimization without cross-crate
LTO. The first passes overlapped work on ownership and driver changes.
Those combined deltas cannot be assigned to a single edit. The separate
isolated comparisons below hold more of the pipeline constant.

| Observation and expected opportunity | Change and measured outcome |
|---|---|
| Repeating roughly 43 ms of validation dwarfed startup. Caching only tokens or syntax would leave most of it. | Validate an embedded catalog with the same compiler during the build and check concrete helpers on demand. With the ownership work, the small CLI fell from 44.29 to 4.59 ms. |
| Wide records still took 38.19 ms because an associated type label triggered an unrelated name conflict. | Distinguish associated labels from global names. The wide case fell to 14.69 ms. Shadowing and user implementations retain full checking. |
| Repeated name scans and deep body clones remained on the library path. | Shared immutable syntax, indexed method and trait candidates, direct lexer dispatch and selective specialization work reduced the library check from 99.25 to 91.74 ms and wide from 15.04 to 13.82 ms. The small case moved from 4.66 to 4.78 ms. |
| Persistent clients repeatedly resolved the same signatures. Parallel work on tiny inputs risked exceeding the body cost. | Admit one successful declaration snapshot and reuse checked bodies. Batch only independent bodies after resolution. Single-core wide moved from 13.05 to 13.27 ms in that short block. Session and worker measurements below test the intended use. |
| Unneeded helper syntax still required decoding. | Move bodies to an indexed section and decode individual blocks lazily. Small fell from 4.53 to 3.71 ms, wide from 13.62 to 12.44 ms. The full library case barely moved. |
| Dataflow copied state across statements and retained finalized acyclic entries. | Sparse reverse liveness changes, ordered missing-place ranges, move-on-final-edge propagation and indexed cleanup reduced a 385-block check from 58.66 to 0.29 ms and 512-value cleanup from 89.51 to 0.36 ms in the [isolated study](../../benchmarks/v09/dev2/ownership.md). |
| Clang discovery took 9.63 ms on an 11.22 ms receipt path. | Bind trusted toolchain inputs at build time and verify the installation, inputs and outputs on every hit. [Driver-only results](../../benchmarks/v09/dev2/backend.md) were 11.22 → 2.57 ms. |
| Debug GlobalDCE cost about 8 ms even if every definition was live. | Prove reachability for a restricted IR subset. [Isolated object generation](../../benchmarks/v09/dev2/dce.md) saved 8.24–9.14 ms. All 12 selected objects and executables matched byte-for-byte. Two forced negative controls produced invalid DWARF ranges, so uncertain or dead graphs retain pruning. |

Preloading complete data definitions initially changed deferred layout
order. Independent comparisons exposed both changed diagnostic ordering and
an incorrect acceptance at 48 rounds. Callback fields also observed type
metadata too early. Complex fields now use the ordinary resolver. The final
suite covers 47, 48 and 49 rounds, callbacks returning borrowed types,
first-error ordering and source locations.

### Final trace and limits

For the [opt-in trace](../../benchmarks/v09/dev2/README.md#opt-in-phase-trace)
and its matched control, 20 trials gave the following medians. Each pair's
99% median intervals overlap. Trace overhead can vary with event frequency
and worker contention. Primary results above use uninstrumented builds.

| CLI workload | Control ms | Instrumented ms | Principal inclusive costs in the trace |
|---|---:|---:|---|
| Small check | 3.72 | 3.79 | Prelude decode 1.78, outside main 0.86, arguments 0.39, program destruction 0.36 |
| 1,024-record check | 12.43 | 12.72 | User body 6.33, modules 2.30, resolution 1.85, outside main 1.20 |
| Fresh development build | 45.19 | 44.77 | Link 24.95, Clang 12.34, semantic check 2.07, cache key 1.26 |
| Unchanged build | 2.52 | 2.57 | Identity 1.09, outside main 0.78, arguments 0.39, receipt lookup 0.04 |
| Trailing comment | 2.46 | 2.56 | Identity 1.10, outside main 0.76, arguments 0.38, lookup 0.05 |
| Changed output | 44.97 | 45.28 | Link 25.14, Clang 12.38, semantic check 2.15, cache key 1.25 |

Clang and linking account for about **83%** of a fresh small build.
Those two serial external steps alone took 37.29 ms, leaving 2.71 ms
for all other work under a 40 ms budget. Changed output required 37.52 ms
for the same pair, already 7.52 ms above the 30 ms edit budget. These
are practical costs of the current backend. A different backend could
change them. An isolated fused invocation took 38.00 ms versus 38.83 ms
for two calls. GCC driving the link and Clang with LLD measured 17.25
and 20.87 ms. Changes to default search policy and binary layout need
independent portability and runtime validation before adoption. Release
optimization remains O3.

The wide check spent 4.27 ms lowering and inferring inside its 6.33 ms
user body. Layout and data structure traffic now deserve more attention
than parallelizing a single small function. Full token interning, arenas
and a replacement inference engine were deferred. They would change
diagnostic ownership and identity contracts for diminishing fixed-cost
returns.

## Comparing actual commands

Twenty randomized rounds followed two discarded warmups. Durations below
are median ms with a warm filesystem. C uses the frontend's syntax and
type checks, Rust requests metadata and tep checks semantics and ownership.
The [contracts](../../benchmarks/v09/dev2/competition.md) describe optimization,
debug information, libraries and execution checks. Comparing a frontend
command to a linked executable would answer a different question.

| Direct hello | dev.1 | dev.2 | GCC | Clang | rustc |
|---|---:|---:|---:|---:|---:|
| Version query | 1.11 | 1.17 | 0.63 | 9.52 | 7.51 |
| First error line | 45.64 | 3.94 | 7.20 | 12.20 | 17.01 |
| Check | 45.68 | 3.78 | 7.25 | 12.76 | 13.60 |
| Release object | 70.52 | 19.50 | 14.16 | 16.24 | 22.18 |
| Isolated link | 25.54 | 24.98 | 15.57 | 23.93 | — |
| Development executable | 104.78 | 45.88 | 27.83 | 38.52 | 40.80 |
| Release executable | 97.65 | 46.73 | 29.09 | 39.85 | 44.55 |
| Run release executable | 0.48 | 0.49 | 0.44 | 0.49 | 0.55 |

The check was 1.92× [1.79, 2.01] and the first diagnostic 1.83×
[1.75, 1.95] faster than the fastest measured external direct tool.
GCC led on startup, object generation, linking and fresh executables.
Changes in tep version-query time, isolated linking and release hello
execution were inconclusive against dev.1. The release binary remained
21,048 bytes in this path. This short run includes process startup, which
limits the conclusions about execution performance.

| Project operation | dev.1 | dev.2 | GCC + Make | Cargo |
|---|---:|---:|---:|---:|
| Fresh hello development | 104.81 | 45.54 | 30.16 | 83.80 |
| Fresh hello release | 97.73 | 46.71 | 31.02 | 82.17 |
| Unchanged hello | 11.48 | 2.79 | 1.41 | 10.38 |
| Append trailing comment to hello | 56.54 | 2.69 | 30.05 | 48.48 |
| Change private arithmetic function | 110.23 | 48.01 | 32.24 | 53.98 |
| Change public arithmetic signature and caller | 110.16 | 48.37 | 31.84 | 56.02 |

Tep's trailing-comment edit was 11.15× [9.98, 11.72] faster than the
fastest external project tool. Make led on unchanged builds and private
edits. The Make-only deleted-output relink took 16.94 ms. Tep cannot yet
recover a deleted executable from separate cached function objects.

### What persisted

The profiled build used one artifact lookup per trial. Fresh and changed
output each missed in all 20 runs. Unchanged and trailing-comment builds
hit in all 20. A layout key is eligible for clean, warning-free code
with unchanged token locations, including an ordinary ASCII comment
body of the same byte length or new trailing comment lines. Moved spans,
untracked macros and other uncertain changes take the full path. The
driver validates receipts even after an input match. A linked hit relies on
a trusted compatible system snapshot. Distributed installations on a
different machine or opaque native build inputs can require a full link.
The ordinary build path remains available. See [the exact policy](../../benchmarks/v09/dev2/backend.md).

Live sessions reuse successful function bodies within a stable declaration
set, including ownership, cleanup and lifted functions. A changed ordinary
body can reuse its neighbors. Edited source is still lexed and parsed.
A change in a public signature, type, implementation, constant, generic
template, cfg or another declaration's location invalidates the snapshot.
Specialization and capability checks rerun. A more precise reverse
dependency graph, persisted typed bodies and per-function native object
reuse remain open. No workspace service is required. A separate daemon
would add project isolation, lifecycle and protocol costs. The measurements
below concern existing clients with explicit session boundaries.

| Live interaction | dev.1 p50 ms | dev.2 p50 ms | dev.2 p95 | dev.2 p99 |
|---|---:|---:|---:|---:|
| Small LSP diagnostic | 43.79 | 2.02 | 2.21 | 2.22 |
| LSP with 512 additional updates | 50.36 | 5.31 | 5.53 | 5.71 |
| LSP with 8,192 additional updates | 148.22 | 51.11 | 55.87 | 55.89 |
| Small REPL expression | 41.97 | 0.90 | 1.05 | 1.06 |

Each of these rows has 20 observations. The upper percentiles are
descriptive. Four additional exploratory rounds found a valid body edit
at 1.16 ms across eight imported modules and 2.54 ms across 64.
Diagnostics took 1.46 and 2.93 ms. The LSP process retained about 15.6
and 17.5 MiB respectively after repair. With 512 or 8,192 operations in
loaded declarations, a REPL expression took 2.38 or 27.94 ms. LSP
processing is still synchronous. The REPL avoids a redundant expression
probe for bindings and still replays history with prior output suppressed.
Keeping interpreter state across inputs would require transactional moves,
resource cleanup and rollback on traps.

### Traits, inference and generated code

The 1,024-obligation probe fell from 92.0 to 47.3 µs, 1.94× [1.83, 2.07].
The index narrows the candidates, preserving the original order for
coherence and ambiguity diagnostics. Full checking of 32 distinct generic
instances fell from 40.72 to 22.84 ms. The 32 constant queries and
1,024-record LLVM IR emission showed no clear change.

One regression survived a repeat. The 1,024-unification batch rose from
94.5 to 101.1 µs. An [additional 40 shuffled rounds](../../benchmarks/v09/results/linux-x64-dev2/inference.json.gz)
gave 94.73 µs [93.62, 95.39] for dev.1 and 98.50 [97.83, 99.34] for dev.2.
Substituting just the old inference source into the dev.2 probe measured
96.93 [96.31, 98.04]. That interval overlaps the current result. The
standalone unifier's machine code grew by six bytes, and the old source
restored the original symbol size. Source changes alone did not explain
the slowdown. Code placement and the surrounding build are still possible
causes. The probe includes fresh variable allocation, class binding,
defaulting and lookup. It does not isolate a single constraint.

For 256 nominal types passed through a generic constructor, exploratory
checks fell from 60.26 to 14.37 ms. GCC took 12.26, Clang 17.24 and rustc
29.17 ms. Fresh release builds fell from 203.36 to 145.12 ms. A generic
body edit fell from 229.07 to 176.67 ms, behind Make at 105.72 and Cargo
at 70.54. Checked peak RSS fell from 26,872 to 17,274 KiB. The release
executable stayed at 39,192 bytes. The four whole-process execution
samples had medians of 0.50 and 0.48 ms. This is too little evidence to
claim a runtime gain. No release optimization level was reduced.

### Memory

[Allocation counters](../../benchmarks/v09/dev2/alloc.md) are separate
from timing. Successful requested bytes over a hello check fell from
127.51 to 3.04 MiB, a 97.6% reduction. The 1,024-record check fell from
165.48 to 18.04 MiB and the 10,000-update check from 482.53 to 157.21
MiB. These totals include temporary allocations. They differ from live
heap size and operating-system high-water marks.

The final isolated lexer processed the 62,290-byte record file at
113.1 MB/s, or 29.8 million tokens/s. It made 16,415 allocation requests.
Each token still occupies 80 bytes before its strings. The short hello
input retained 160 extra bytes of vector capacity. A new representation
would need to keep exact raw spellings, comments and diagnostic locations.

| Largest individual peak, median KiB | dev.1 | dev.2 |
|---|---:|---:|
| Fresh hello check | 24,602 | 12,040 |
| Unchanged hello project | 53,556 | 8,058 |
| Unchanged standalone release receipt | 53,608 | 7,380 |
| Fresh development executable | 74,420 | 74,572 |
| Fresh release executable | 79,056 | 79,036 |

The external toolchain still sets the largest peak during fresh native
builds. Further frontend reductions alone cannot eliminate that peak.

Three separately observed Linux runs per driver gave the medians below.
The hardware event group counts user-mode work in the process tree. A
separate tracing run counts syscall entries. RSS samples sum processes,
so shared pages can be counted twice and short peaks can be missed.

| Workload | Sampled tree KiB | Instructions, millions | Branch misses | Cache misses | Syscalls | Executions |
|---|---:|---:|---:|---:|---:|---:|
| Hello check | 24,776 → 12,012 | 325.9 → 18.3 | 1,429,621 → 74,232 | 709,246 → 55,696 | 207 → 105 | 1 → 1 |
| Check 1,024 | 32,824 → 17,844 | 481.4 → 93.3 | 1,643,165 → 161,166 | 1,249,075 → 162,403 | 275 → 130 | 1 → 1 |
| Fresh development | 100,704 → 87,480 | 517.6 → 154.7 | 2,762,546 → 1,092,485 | 2,041,121 → 855,996 | 6,400 → 4,849 | 6 → 4 |
| Unchanged | 59,820 → 7,096 | 38.0 → 10.1 | 179,054 → 17,880 | 298,822 → 29,544 | 1,016 → 321 | 2 → 1 |
| Message edit | 101,644 → 87,648 | 518.2 → 154.9 | 2,757,441 → 1,094,098 | 2,017,599 → 854,365 | 6,446 → 4,901 | 6 → 4 |

## Scale and parallelism

The generated input carries a bounded integer through a chain of arithmetic
updates. Each helper contains at most 256 updates. N counts operations.
All tools checked fresh input pinned to one physical core. There were three
timed trials per cell up to 100,000 and one thereafter, following a
discarded warmup. Treat the full table as exploratory. The largest runs
used the current and immediately preceding compiler plus C and Rust to
bound time and memory on the shared workstation.

| N | 0.8 ms | dev.1 ms | dev.2 ms | GCC ms | Clang ms | rustc ms |
|---:|---:|---:|---:|---:|---:|---:|
| 10 | 61.52 | 46.52 | 4.19 | 7.51 | 12.98 | 15.20 |
| 100 | 63.28 | 47.15 | 4.57 | 7.73 | 13.34 | 17.63 |
| 1,000 | 114.10 | 56.00 | 8.57 | 10.82 | 15.85 | 40.05 |
| 10,000 | 582.10 | 145.58 | 53.66 | 45.01 | 41.61 | 266.50 |
| 50,000 | 2,650.31 | 567.45 | 262.43 | 205.85 | 153.34 | 1,331.98 |
| 100,000 | 5,264.16 | 1,095.33 | 505.61 | 416.83 | 293.82 | 2,609.41 |
| 500,000 | — | 5,370.35 | 2,589.97 | 2,460.18 | 1,423.84 | 13,442.73 |
| 1,000,000 | — | 10,665.01 | 5,134.13 | 5,362.21 | 2,843.80 | 27,440.88 |

The million-operation tep source had 1,019,538 lines. Its peak was 4.41
GiB compared with 4.71 for dev.1, 0.90 for GCC, 0.50 for Clang and 5.24
for rustc. Clang scaled better than tep on this workload. The difference
between GCC and tep at a million operations needs repeated observations.

The parallel comparison uses one fixed file of 32,768 operations and 129
bodies. Each setting had 20 trials with the same eight physical cores
available. The host has four performance cores and four efficiency cores.

| Worker limit | Median ms | 99% range | Speed vs serial | Peak MiB |
|---|---:|---:|---:|---:|
| 1 | 176.09 | 168.80–180.18 | 1.00× | 158.4 |
| 2 | 138.19 | 133.89–143.82 | 1.27× | 159.8 |
| 4 | 121.05 | 116.42–129.80 | 1.45× | 161.1 |
| 8 | 114.54 | 110.46–123.63 | 1.54× | 164.7 |
| Automatic | 120.83 | 116.01–128.58 | 1.46× | 161.1 |

The four- and eight-worker intervals overlap. In an instrumented serial
run, 60.78 ms went to loading and parsing the single file and 12.97 ms to
destruction out of 180.16 ms. If those two costs stay fixed, even making
everything else free limits this input to about 2.44×. A separate
eight-worker trace spent 43.44 ms in semantic analysis, down from 105.64,
but 23.96 ms in destruction. Per-body timers overlap. The trace mutex
also adds contention. These two traces explain where to investigate,
without assigning the difference entirely to thread scheduling.

### Multi-module and application checks

In a complete 64-module LSP session the profiler recorded 257 hits and
68 misses for body checks and the same counts for parsing. This includes
opening the project, editing, rejecting an invalid value, repairing the
source and closing the session. [Trace data](../../benchmarks/v09/results/linux-x64-dev2/session-trace.json.gz)
is available separately. Across two timed 64-package builds of a selected
application, median development time was 59.38 ms against 124.15 for dev.1,
1,229.97 for Make and 1,072.20 for Cargo. The C and Rust controls create
separate libraries. Tep checks the selected closure as one unit. A
dependency edit cost 59.79 ms against 44.86 for Make and 78.19 for Cargo.
These different packaging costs matter when interpreting the result.

Three direct release trials per application produced the following
exploratory project-specific medians in ms. Every program ran against its
output oracle. The applications differ in library placement and total
features. Rust JSON uses the Cargo comparison in the full tables.

| Application | dev.1 | dev.2 | GCC | Clang | rustc |
|---|---:|---:|---:|---:|---:|
| Nested control flow | 104.84 | 51.43 | 37.73 | 46.06 | 54.17 |
| Calculator | 218.40 | 181.26 | 84.54 | 60.46 | 164.03 |
| File search | 226.73 | 184.29 | 74.55 | 75.44 | 295.49 |
| Word frequencies | 343.46 | 307.10 | 80.24 | 80.85 | 345.26 |
| Concurrent statistics | 474.07 | 432.66 | 83.54 | 77.60 | 645.56 |
| JSON formatting | 423.63 | 391.10 | 59.92 | 69.01 | — |

## Method and provenance

The [baseline machine](BASELINE.md) is an Intel Core i5-13420H running
Linux x86-64. CPU 4 was used for the single-core results. Tool versions
and commands are in the raw observations. The system governor and desktop
remained under OS control. The order seed was 90317. Compiler versions
were shuffled within rounds, while edits within a build followed dependency
order. The archived driver SHA-256 values identify the actual binaries.

| Compiler | SHA-256 |
|---|---|
| 0.8 | `1238406ae31e138d22cb0ef7b7dbfd80155b084ec0572058b9126b0fda8139a4` |
| dev.1 | `0cce14d36f174566c0628d1e30e58219c06c73e4ecc82f5a7fb69767b4b97072` |
| dev.2 | `f0fcd0e01d5eb7029f38ccfa93c6c6c23fc685b9cd65af4bacb6e590a54f39e8` |

The lab uses exact binomial sign intervals for population medians with at
least 99% marginal coverage when enough observations exist. Ratios divide
opposite interval endpoints. The fastest-competitor bounds take minima
over all measured competitors. The union bound gives at least 98% coverage
per two-compiler comparison and 96% for a direct comparison to three
external tools. These statements assume independent trials. Shared thermal
and scheduling effects can violate independence. There is no correction
across rows. For fewer than 20 trials or an interval spanning 1, refrain
from a performance verdict.

## Validation

The [validation guide](../project/validation.md) lists the commands and
prerequisites. These results cover the compiler identified above. The
[reproduction guide](../../benchmarks/v09/dev2/README.md) describes the
separate performance and correctness runs.

| Check | Observed result |
|---|---|
| Locked workspace | 274 tests passed in debug and 274 in release. None failed or were ignored. Formatting and Clippy passed, including Clippy with profiling enabled. |
| Clean and incremental compilation | The unchanged dev.1 driver and dev.2 agreed on 83 accepted and 24 rejected edits, including repeats. The oracle checked status, diagnostics and locations, MIR, LLVM IR, debug line tables and execution where applicable. Rejections preserved existing executables. |
| Cache integrity | Regression tests exercised changed or missing dependencies, renames, symlinks, corrupt receipts and artifacts, interrupted publication and simultaneous builds. |
| Ownership and execution | 100 seeded move and branch cases, 63 interpreter versus native examples, 128 Unicode cases and 573 decimal cases passed. The [ownership study](../../benchmarks/v09/dev2/ownership.md) includes separate dataflow and cleanup checks. |
| Sanitizers and concurrency | The runtime sanitizer suite passed, as did 2,580 benchmark checks with AddressSanitizer, leak checking and C undefined behavior checks. The concurrency suite passed 32 programs including ThreadSanitizer runs and three link checks. |
| Applications | All 15 packages passed in debug, release and sanitizer configurations. The task API suite checked 64 HTTP cases, concurrent updates, rollback, restart persistence and invalid configuration and database inputs. |
| Cross-target output | Both C and constant palette exports passed IR and object verification on all 17 targets. Browser ABI, traps, UTF-8, memory growth, 4,096 SIMD combinations and hosted WASI execution passed. |
| Hosted Linux | Native x86-64 and QEMU guests for i686, ARMv7, AArch64 and RISC-V passed C shared-library callbacks and layout, file I/O, two applications, concurrency and metaprogramming comparisons. NEON and RVV saturation tests passed. |
| Freestanding | Freestanding checks, the x86-64 kernel and QEMU board tests for Cortex-M, AArch64 and RISC-V passed. |
| Interactive tools | REPL and LSP regressions, the VS Code unit and packaged extension host tests, Node and browser playground tests, and offline dashboard checks passed. |
| Project and distribution tools | Book, template, registry, watcher, debugger, documentation server and offline vendoring checks passed. The Linux installer verified the toolchain, tested, built and ran a new project, then uninstalled it from a temporary prefix. |

The WASI and ecosystem runs passed after selecting the local Zig driver
with `TEP_ZIG`. Board tests needed the installed QEMU binaries on `PATH`.
The Windows x86-64 and macOS ARM64 drivers cross-compiled with Zig on
Linux. The Windows linker ignored automatic image-base and deprecated
optimization options. The macOS build used Zig's SDK stubs. Neither host
has native installation, execution or timing results.
