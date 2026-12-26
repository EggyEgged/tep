# How to interpret the 0.9 measurements

[Run the suite](../../benchmarks/v09/README.md) · [Baseline](BASELINE.md) · [Results](RESULTS.md)

The [dev.5 protocol](../../benchmarks/v09/dev5/README.md) repeats the
86 kernels with nine implementations, 30 timing rounds, 20 separate RSS
rounds and three heap observations. It retains strict joint wins. Two
additional questions allow a constant peak-heap tie and then require the
upper RSS interval endpoint to stay within 64 KiB of the control's lower
endpoint. Interval overlap alone cannot establish that bound. Warm tails
summarize per-call batch means. New-seed replay, changed layouts, changed
allocators, application trials and development pilots remain separate.
See the [full results](DEV5.md) and [memory scope](MEMORY.md).

The [dev.4 protocol](../../benchmarks/v09/dev4/README.md) uses the same 86
kernel contracts with a frozen dev.3 control, a separate equal-call RSS
pass and an [instrumented heap census](MEMORY.md). Its counts use the
dev.4 sample sizes and decision rules.

## Comparisons

| Class | Contract | Example |
|---|---|---|
| A · Idiomatic | Same tested result and work domain, language-specific libraries, representations and resource management | Hash map, text parsing, cancellation |
| B · Matched | Matched algorithms, input representation and arithmetic on the bounded domain | Binary64 dot product, heapsort, SQLite sequence |
| C · Optimized | Explicit optimized variant in each language | Four packed lanes or transposing the right operand, including its cost |
| D · Applications | Complete existing tep package against standalone controls for the exercised routes, flags, outputs and error classes | Word frequency, compact JSON, HTTP |
| E · Deployment | Executable launch, linked image, WebAssembly instantiation and calls | Standalone switch trace, browser escape |
| F · Toolchain | Compare the two tep versions using the same fixtures and commands | Ownership, edit diagnostics, build receipts |

An observation in A or D includes the cost of the chosen API. For example,
the tep CSV app retains an owned table and the controls accumulate fields
while parsing. C and Rust cancellation use lazy parent links. tep can
register active waiters. Read the detailed contracts for
[compute](../../benchmarks/v09/profiling/compute.md),
[library](../../benchmarks/v09/profiling/library.md),
[systems and applications](../../benchmarks/v09/profiling/systems.md),
[editor](../../benchmarks/v09/profiling/editor.md) and
[deployment](../../benchmarks/v09/profiling/deployment.md).
These controls are equivalent on the specified data and checks. They
are not complete implementations of every tep package feature.

## Inputs and correctness gates

The 86 kernel IDs have independent Python models and base sizes in
`harness/{compute,library,systems}.py`. N, 2N and 4N count the units in
those files. Matrix N denotes a side length. The main timing seed is 913.
Each native build first passes the oracle at lengths 0, 1, 2, 7, 31,
N, 2N and 4N plus four randomized lengths and varied seeds. Worst cases
include complete search misses, ordered tree insertion, fragmented heap
churn and repeated collisions in the conformance tests. The timed driver
checks the first two outputs and verifies the unsigned sum over its whole
batch. Every input is generated or read by the implementations. No
language-specific timer or precomputed result enters the kernel. The same
opaque observer prevents optimizing away the required output buffers.

Floating-point checks use exact bits or exact integer counts on the finite
domain. No fast math or opt-in change of semantics is used. C contraction
is disabled. Wrapping arithmetic is explicit where required by the
model. Bounded arithmetic in competing implementations stays in range.
The separate instrumented builds apply ASan to generated LLVM functions
and ASan/UBSan to C including the hosted runtime, with leak detection.
Rust controls receive the same oracles. The sanitizer suite does not
supply a Rust sanitizer or retroactive C frontend checks for LLVM IR.

For the seven CLIs, fixtures and expected stdout come from Python.
Launching the executable, reading data, producing the full answer and
waiting for exit are timed. Invalid examples check diagnostic presence
and error status before admission. The calculator checks its exact
diagnostic and prompts. The HTTP client validates status, headers, bytes,
connection behavior, and task identifiers and logs as applicable.
`mtproc` and `taskapi` currently have only paired tep implementations.
Missing toolchains or optional dependencies are recorded as unavailable.

## Compilation boundaries

- All kernels use a separately compiled Clang driver, even for LTO.
  The only C glue outside the existing tep runtime observes results,
  collects metrics and calls the exported kernel. Each compiler builds
  the full group. Exact commands and setup time are in `builds`.
  File sizes for those binaries repeat across rows within a group.
- Portable uses generic x86-64 code, dynamic system linkage, O3 for
  Clang and GCC and rustc opt-level 3, one codegen unit, abort on panic.
  Rust's standard library can be embedded. Native separately uses
  `-march=native` or `target-cpu=native`. tep emits verified LLVM IR which
  Clang optimizes. The language driver and its library sources remain
  those of the corresponding checkpoint.
- The tuning subset changes one configuration at a time. It uses O2
  for each language, full LTO inside the kernel build, static system
  linkage, or PGO. PGO generates a separate training binary, verifies five
  invocations per selected kernel at seed 211, merges LLVM profiles or
  uses GCC's generated data, then rebuilds for seed 913. Training is
  excluded from final build time. Static glibc linkage can still require
  shared components for unrelated hosted functions such as dynamic
  loading. No fully self-contained networking claim follows from this test.
- Portable applications use the tep package release build. Native apps
  use the same package emitted as IR with a CPU-native Clang link.
  C controls use Clang and GCC at O3, Rust controls opt-level 3. Shared
  libraries include SQLite 3.55.0, yyjson 0.13.0 and GLib 2.90.2 on this
  host. The JSON Rust CLI uses serde_json. Dependency costs stay visible.
- Phase timings use the same out-of-tree Rust probe against each tree.
  Source loading, restoring consumed syntax and destruction of returned
  values are outside the phase interval. `resolve` calls `World::collect`,
  `check` is the complete semantic check and includes earlier work,
  `ownership` re-verifies the resulting main body, and `llvm` emits IR.
  The latter two use the checked program. These phases overlap and cannot
  be summed. Type inference, generic specialization and trait solving are
  exercised jointly. The matrix and constant-evaluation checks time
  whole CLI commands. Macro expansion uses the public expansion API.
  Every wide fixture is also run and checked against the arithmetic sum.
- The additional semantic probe isolates the production unification source
  in an out-of-tree module because the original module is private. Each
  repetition creates variables, unifies integer types, defaults a float
  and checks the results. Trait queries alternate positive and negative
  implementations. Constant queries evaluate distinct integer expressions.
  The specialization fixture checks 8, 16 or 32 concrete identity instances
  and verifies the resulting program sum. It times the complete checker,
  including generic expansion and ownership.
- A clean build uses a new source and output directory. The same file
  immediately exercises receipt reuse. A private string edit must then
  change the executable's output. Shared tool and filesystem caches may
  be warm. Separate Clang object and link rows reuse previously generated
  inputs. They never subtract timings of unrelated commands.

## Trial design and decisions

A file lock prevents overlapping runner jobs. Compiler order is shuffled
within each round using seed 90317. The main comparisons start at 20
separate processes per implementation. Kernel harnesses perform a
first-call measurement and another warmup, then time an in-process batch
on CLOCK_MONOTONIC. Two pilots choose a count targeting 2 ms in the main
runs. Every call includes the workload's own allocations and teardown.
`tep bench` includes process startup and is unsuitable for this interval.
For commands, services and interactive sessions two warmup rounds precede
the measured rounds. The phase probe discards its first observation and
repeats to at least 2 ms. New processes can share warm OS pages. No cache
flush, reboot or CPU frequency lock was performed.

Kernel repeats use 60 trials targeting 6 ms for selected uncertain, winning
and regressing rows. Deployment repeats use 60 trials and a 10 ms Wasm batch target. A separate portable sensitivity run varies the
seed across 60 rounds, shares inputs and repetition counts across
implementations and checks each batch. Its input list and checksums are
saved. Each repeat remains a separate report row. Looking again after a
screening result does not provide a suite-wide error guarantee.

For each participant the runner sorts trial durations, reports the median,
mean, sample standard deviation, unscaled median absolute deviation,
interpolated IQR, range, p50, p95, p99 and calls per second. For the
median interval it chooses the largest k with

```text
2 × sum(binomial(n, i), i = 0 … k−1) / 2^n ≤ 0.01
```

The endpoints are observations k and n+1−k in one-based order. At n = 20
they are the fourth and seventeenth values. Assuming independent draws
from stable populations, the union bound gives at least 95% simultaneous
coverage of up to five medians **within one row**. This is conservative.
Shared frequency drift, repeated inputs and scheduling can violate those
assumptions. There is no multiplicity correction across workloads.

C uses the minimum of Clang and GCC medians, or only Clang on Wasm where
GCC is unavailable. The overall comparison uses the minimum among all
eligible rivals. Divide the minimum of their lower endpoints by tep's
upper endpoint, and the minimum upper endpoint by tep's lower endpoint.
The resulting interval accounts for uncertainty in which competitor is
fastest. A lower bound above one favors tep. An upper bound below one
favors a competitor. Its label names the fastest observed compiler's
language, without implying that it also beat the other competitor
significantly. Otherwise report inconclusive. No win is assigned below
20 trials. A missing required participant gives unavailable. Decisions
use full precision. A 0.8 win flags a time regression. Additional direct
allocations or growth over 5% in requested bytes or stripped size trigger
separate inspection flags. They are single observations.

## Counters and limits

The Linux driver uses a user-mode perf_event_open group for cycles,
instructions, branch misses and cache misses. It rejects unscheduled or
multiplexed groups and saves available sample counts. Per-call values
divide batch counters by the repetitions. IPC is the median of per-batch
ratios. Events cover the calling thread and exclude kernel and worker CPU.
Hardware cache events are CPU-specific. Logical GB/s for copy and fill
counts the eight explicit transfers and a read as well as a write for
copies. This differs from measured DRAM traffic.

A separate link wraps direct malloc, calloc, realloc and posix_memalign
requests. Realloc counts the full request. The census misses internal
allocator calls in shared objects, includes setup inside a kernel and
measures requested bytes rather than retained memory. The launcher uses
a small parent and wait4 peak RSS. Zero readings appear as unavailable.
The histogram's independent stack probe measures caller stack depth at
one observation point. The churn probe reads glibc mallinfo2 immediately
before replacing the last old block. Free bytes excluding the top chunk
indicate reusable non-contiguous space. Tcache, bookkeeping, page
retention and the size distribution preclude interpreting this number
as total fragmentation or leaked bytes.

`cold_ns` is first invocation in a fresh process. `wall_ns` includes the
complete process. The Wasm harness records module setup and first call
separately. Service rows use elapsed batch time divided by requests.
`events_ns` holds individual response latencies, at least 1,280 per
implementation and row. Only these nearest-rank event p50/p95/p99 values
describe individual request tails. Other percentiles describe the
distribution of trial averages. A single build duration is setup evidence.
Use the repeated compiler rows for build performance claims.
