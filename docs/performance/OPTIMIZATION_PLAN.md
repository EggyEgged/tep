# Continuing the 0.9 optimization campaign

[Starting data](BASELINE.md) · [Measured gaps](BOTTLENECKS.md) · [Reproduction](../../benchmarks/v09/README.md)

These are experiment priorities. The expected ranges are engineering
hypotheses for named local tests, **not measured improvements**. Every
checkpoint should retain the 0.8 reference and add the last accepted
candidate. Rank by repeated cost and reach, then by confidence, engineering
effort and the chance of changing behavior. The prelude and first set of loop
experiments have been completed. See the [compiler results](DEV2.md),
[native results](DEV3.md), [runtime and memory study](DEV4.md),
[algorithm results](DEV5.md) and [concurrency results](DEV6.md) for measured outcomes. The opening table
records the original predictions. Current priorities follow below.

| Checkpoint | First experiment and measured reason | Expected local gain | Confidence | Effort | Correctness risk | Depends on |
|---|---|---|---|---|---|---|
| dev.2 | Separate prelude checking from user work. Checking 256 records already takes 44.45 ms | 20–50% of repeated checks | Medium | High | High | Stable source and target identities |
| dev.3 | Prove safe loop ranges. Vector addition retires 173k instructions versus 71k in Clang | 10–30% in construction-heavy loops | Medium | High | High | Checked MIR and panic order |
| dev.4 | Remove an allocation per cooperative yield, currently 517 requests for 512 yields | Eliminate 512 requests, test 5–20% time reduction | High on requests, low on time | Medium | High | Future pinning and drop invariants |
| dev.5 | Stream field handling. Portable CSV takes 4.86 ms versus 1.41 ms for Rust | 20–50% on the CSV app | Medium | Medium | Medium | Borrowed buffer and UTF-8 lifetime tests |
| dev.6 | Batch submissions and reduce redundant wakes. 128 one-yield tasks take 138 µs | 20–50% on batch throughput | Medium | High | High | dev.4 ownership and cancellation work |
| dev.7 | Audit unused dynamic dependencies. Empty launch costs 381 µs versus GCC's 328 µs | 3–12% on tiny dynamically linked programs | Medium | Medium | Medium | Target-specific link and import tests |
| dev.8 | Validate robust placements, training and instruction selection. A fixed object varied from 24.47 to 32.28 µs | Resolve small effects and reject fragile gains | High on measurement, unknown on speed | High | Medium | All prior campaigns, independent hosts |

## 0.9.0-dev.2 · Compiler and incremental builds

1. Add opt-in per-pass counters to `compiler/tep_compiler/src/check/mod.rs`,
   `resolve.rs`, `infer.rs`, `traits.rs` and `check/specialize.rs`. Count
   checked prelude bodies, unique substitutions, repeated trait queries,
   AST clones and invalidated modules. Distinguish work performed once
   per process from work performed once per project. Maintain a control
   build to quantify instrumentation cost.
2. Cache an immutable, span-preserving prelude for the exact edition,
   layer, target, features and source digest. Keep validation of unused
   public definitions. Use new identities or remap spans on changed
   sources. Then test local propagation of changes in `tools/tep/src/modules.rs`,
   `lsp/` and `repl.rs`. A 44 ms edit has far more room than transport alone.
3. Trace the 11.54 ms hit path in `cache.rs` and `artifact.rs`. Test
   reuse of verified tool identity within a watcher session. Check
   dependency graph canonicalization and avoid hashing duplicate nodes.
   Preserve receipt verification of changed outputs.
4. For `borrowck/live.rs`, compare sparse point deltas and immutable
   shared projection maps with the existing ordered maps. Charge both
   creation and destruction. Keep witness order exact. Compare 256–1024
   locals, dense loops, partial moves and invalid programs.

Require identical diagnostics, spans, MIR and lockfiles under private
edits, changed imports, macros, dirty output files, stale tool paths and
fresh sessions. Measure peak RSS alongside latency. Never cache a
failed analysis as a successful one.

## 0.9.0-dev.3 · LLVM and native code

1. In `compiler/tep_llvm/src/emit/{alloc,arithmetic,checked}.rs`, start
   with canonical fixed-length loops. Price a single preheader proof of
   the capacity and induction range. Keep a checked fallback with original
   first-failure diagnostics. A 4096-element add is 9.91 µs versus a
   6.90 µs control and a 0.89 µs partial dependency budget.
2. Inspect optimized IR for repeated bounds, overflow, alias and bailout
   edges. Compare guarded versioning, inlining, dynamic stride removal
   and checked bulk initialization. Never publish a larger length before
   all corresponding elements are owned. Check zero sizes, overflow,
   allocation failure, overlap and early cleanup.
3. Investigate the address-sensitive heap branches with the layout
   harness. Prefer a select for side-effect-free child choice only where
   both operands are already valid. Never evaluate a missing child or
   duplicate a comparison callback. Recheck branch misses, instruction
   counts and spills under five placements. Check enum tag loads and
   duplicated cleanup blocks in `data.rs` and `cleanup.rs`.
4. Try explicit tiling and shape specialization while preserving ordered
   reductions. Check tails at non-vector widths, exceptional floating
   values, strict alignment on bare targets, object generation on the
   full matrix, Wasm traps and actual AArch64 board execution.

### Dev.3 findings and carryover

The [guarded loop work](LLVM_OPTIMIZATIONS.md) cut portable vector-add
instructions from 173k to 67k. Accommodating another version increases
the size of hot functions. Start future loop work by partitioning
the costs of initialization, arithmetic and ordered observation. A
single-arm unswitch reduced sequential scan instructions but slowed
random reads. Measure both before extending the proof to joins.

The [development linker](MODES.md) moved the fresh build below 40 ms.
The 36.53 ms private edit still needs another 6.53 ms to reach 30 ms.
Compare exact affected-object reuse with the cost of a smaller module
and a second link. Require debug parity, complete dependencies and
correct specialization and symbol invalidation before enabling reuse.

## 0.9.0-dev.4 · Allocation and layout

Prioritize allocation-heavy operations that remain visible in applications.
Check per-yield allocations and cancellation first. Then measure contiguous
CSV field handling, hash-table metadata probes and branch history across
layouts. Repeat the 2,048-entry hash-set case on a second physical CPU.
Use the [complete ledger](../../benchmarks/v09/reports/linux-x64-dev3/REPORT.md)
to gate regressions against dev.3. Keep all previous references.

1. In `runtime/async.inc` and `compiler/tep_llvm/src/emit/async_sm.rs`,
   test a yield state inside a proven stationary parent frame. Preserve
   first Pending, wake, later Ready, cancellation and destruction before,
   during or after suspension. Preserve ordinary escaping futures.
2. Compare a coallocated task, result and environment with separate
   allocations in `runtime/thread.inc`. Prove alignment and layout at
   each size. Handle partial initialization, cancelled submission, thread
   spawn failure, panics, cross-thread drops and shutdown. Run TSan.
3. Inspect `runtime/buffer.inc`, `compiler/tep_compiler/src/layout.rs`
   and `compiler/tep_llvm/src/emit/data.rs`. Test bounded reserve hints,
   redundant intermediate buffers and field arrangement for private
   types. Do not silently change observable capacities, enum/FFI layout
   or public ownership semantics. Compare stack depth, allocator holes,
   peak RSS and live bytes on long-lived mixed heaps. Use the measured
   149 kB of non-top free space at N = 2048 as a starting observation.

### Dev.4 findings and carryover

[Measured results](DEV4.md) and the [heap study](MEMORY.md) cover the
immediate-yield, pool, cancellation, collection, conversion and parser
experiments above. Use dev.4 alongside the preserved dev.3 baseline.
The dev.4 study set the priorities below. Several experiments had
stronger starting points.

- **dev.5** Compare streaming statistics with the new span-based CSV table.
  Eliminate the remaining scalar JSON document per element where trait
  semantics permit. Preserve custom serializer error order. Repeat hash
  probing on independent hardware before changing the table.
- **dev.6** Start with the coallocated task and intrusive cancellation links.
  Measure fairness with live timers and many wake sources. An isolated
  self-waking loop cannot validate reactor latency.
- **dev.7** Measure startup, dynamic dependencies and code size again
  after link changes. Keep toolchain edit costs separate from startup.
- **dev.8** Repeat the [regression ledger](../../benchmarks/v09/reports/linux-x64-dev4/REGRESSIONS.md)
  on other physical CPUs and allocators. Include the hot-set and uniform
  cache traces and report resident memory separately from allocator requests.

## 0.9.0-dev.5 · Collections, formatting and parsing

[Implemented work and tradeoffs](ALGORITHMS.md) · [Reproduction](../../benchmarks/v09/dev5/README.md) · [Adverse results](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md)

The portable 256-format workload now makes zero heap requests. The
128-integer JSON round trip uses 15, down from 291 in dev.4. In the
new paired study, short-float parsing at 256 items took 2.607 µs against
2.875 for dev.4 and 2.919 for Rust. The older 5.46× estimate applied
before the dev.4 parser changes. Keep difficult rounding, generic sort
comparators and custom serializer fallbacks in the validation set.

### Priorities recorded at dev.5

1. **dev.6** starts with the largest scheduling losses. Instrument
   ownership transfers, queue delay, OS wakes and worker service times.
   In parallel, design a bounded file-to-visitor interface that reconciles
   late UTF-8 failures with earlier parsing errors. Compare a single input
   chunk, deliberately split records and a full-sized file. Charge retained
   capacity, interrupted reads and partial output. Profile calc prompts
   before testing any new buffering. The rejected line-staging trial
   motivates a caller-owned input API with explicit partial-consumption
   behavior. Preserve interactive flushing.
2. **dev.7** measures the cost of the additional library code before
   choosing size and cold-start tradeoffs. The portable linked library
   driver grew by about 4 KiB. Compare per-width linkage, outlined cold
   paths, table density and frame budgets. Prototype split control bytes
   for hash tables only with collision, failed rehash, deletion, seeded
   hashing and destructor equivalence. Include difficult full-range
   integer sorts in the text-size and cache study.
3. **dev.8** retests the full matrix, including the seven dev.5 time
   losses, all strict and bounded joint outcomes, large applications
   and the three previously unobserved file-heap families. Use separate
   architecture and toolchain cohorts. Confirm small wins in independent
   blocks with held-out distributions. Record high-quantile uncertainty
   from a dedicated long service run. No per-benchmark alignment choices.

## 0.9.0-dev.6 · Concurrency, networking and async

The [study](DEV6.md) records two full matrices. The first exposed a
two-worker reduction regression. Keeping stateless callback symbols
through the parallel pipeline eliminated a call per element without
changing the number of active lanes. The [ledger](../../benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md)
retains regressions and placement sensitivity. Read the
[async](ASYNC6.md), [shared memory](CONCURRENCY.md) and
[network](NETWORKING.md) notes before modifying these paths.

1. A suspended HTTP connection still holds 16,864 B across two frames.
   First separate the buffer and shutdown arms by lifetime. Compare 1,
   64, 1,024 and 4,096 sessions under a process limit. Reject a smaller
   frame if it increases allocator traffic or leaves a dangling slice.
2. The worker-pool retry comparisons against dev.5 remain unresolved.
   Test local queues with stealing against the shared queue at identical
   active-lane counts. Include remote submissions, timer lateness, a
   blocking job, cancellation and shutdown. Cap queued memory and compare
   sleep time and the worst service gap before accepting any spin policy.
3. Measure the bounded channel at capacity 1, 63 and 64 with owner
   transfer and real payload drops. Separate lock contention and wake
   calls from cache-line transfer before considering a separate SPSC path.
   A cloned endpoint must keep its MPMC contract.

## 0.9.0-dev.7 · Binary size and deployment

Retain the final dev.6 compiler and archive as the comparator. Track
stripped and unstripped images, cold start, peak and idle RSS, and
compile time together. Start with a linker map and a minimal program
before changing optimization defaults.

1. Audit link maps, retained sections and imports in
   `compiler/tep_llvm/src/toolchain.rs`. Test conditional math linkage
   and split unused hosted dependencies. Check FFI, dynamic loader,
   reproducible builds, symbols, unwind/debug information and startup.
2. Compare freestanding entry sections and archive members with the
   4,528-byte Clang image. Test Wasm import pruning against the 470-byte
   stripped Clang module while keeping the same exported surface, memory
   growth, integer traps and panic behavior.
3. Run native measurements on independent ARM64, Windows and macOS
   machines where available. Keep cross-object verification and QEMU
   boot checks distinct from native latency, power and cache data.
   Test strict alignment and MMU-off execution on bare AArch64.

## 0.9.0-dev.8 · Competitive validation

1. Reproduce at least the 516 historical rows on a second physical
   machine, including an ARM64 host where available. Preserve all losses
   and open rows. Recheck the direct callback under different LLVM versions.
2. Repeat the worker applications with disjoint language and file data.
   Match active participants as well as configured pool sizes. Use an
   independent authorized generator host for network tests. Retain
   per-offer deadlines, idle connection cost and CPU by role.
3. Compare matched production configurations with maintained C libraries
   and Rust runtimes. Require the same database semantics and protocol
   error behavior before extending a narrow benchmark claim to a service.

Freeze the workloads before running fresh machines. Compare release,
O2, LTO, static and representative PGO configurations under matched CPU
policies, with disjoint training and test inputs. Include a deliberately
unseen data distribution and randomize layout in an auxiliary experiment.
Publish per-implementation flags, dependency revisions, thermal policy and
failed or incompatible runs. Recheck gains below 5% with longer trials
and independent repetitions. Predeclare the primary row family and
correction if making a family-wide statistical claim. Restore any safety,
error or portability behavior before accepting a performance result.
Keep the individual regression ledger, including slower small inputs
and unavailable measurements, in every checkpoint.
