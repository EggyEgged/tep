# Continuing the 0.9 optimization campaign

[Starting data](BASELINE.md) · [Measured gaps](BOTTLENECKS.md) · [Reproduction](../../benchmarks/v09/README.md)

These are experiment priorities. The expected ranges are engineering
hypotheses for named local tests, **not measured improvements**. Every
checkpoint should retain the 0.8 reference and add the last accepted
candidate. Rank by repeated cost and reach, then by confidence, engineering
effort and the chance of changing behavior. The prelude and first set of loop
experiments have been completed. See the [compiler results](DEV2.md)
and [native results](DEV3.md) for measured outcomes.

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

## 0.9.0-dev.5 · Collections, formatting and parsing

1. Implement a streaming statistics path behind the existing CSV grammar
   in `library/std/csv.tep` and `examples/apps/csvstats`. Preserve escaped
   delimiters, CRLF, quoted newlines, invalid UTF-8, field limits,
   numeric rounding and failures. Measure retained memory and compare
   against the materialized API. Separately fuse typed JSON integer
   decoding in `library/std/json.tep` to reduce 536 requests per 128 values.
2. Test pre-sized direct formatting and borrowed lookup on repeated
   words. The 256-format win still costs 778 allocation requests.
   In `library/core/{strings,text}.tep`, compare a two-pass exact-size
   builder, small constant-needle specialization and bulk delimiter
   scanning. The two discarded streaming implementations are controls.
   Include empty patterns, multibyte text, result capacity and failures.
3. In `library/alloc/collections.tep`, inspect the cost of empty-slot
   initialization before trying smaller metadata or grouped probing.
   Keep duplicate identity, collision repair and failed rehash behavior.
   Compare alternative pivot and partition strategies in `alloc/vec.tep`
   across sorted, reverse, repeated and random inputs. Preserve stable
   order where promised, comparator side effects and exact drop counts.
4. Separate locale setup, conversion and round-trip checks in
   `runtime/io.inc`. Test a reusable locale with safe teardown only
   after profiling. Preserve negative zero, ties, underflow and overflow.
   The 16.33 µs short-float test is still 5.46× Rust time.

## 0.9.0-dev.6 · Concurrency, networking and async

1. Use dev.4 counters to split queue, allocation, wake and reactor time.
   In `runtime/async.inc`, measure wake coalescing, a bounded local ready
   list and timer fairness separately. In `runtime/channel.inc` compare
   wrap branches against modulus and batch notifications. Check
   disconnect, FIFO, cancellation races, timeouts and lost wakeups.
2. In `library/std/par.tep` compare fresh and retained pools at one,
   two and four workers. Separate input generation and scheduler cost.
   Current 156.69 µs at four workers is close to 163.75 µs at two.
   Retain a sequential fallback for small inputs after measuring crossover.
3. In `library/std/{io,http}.tep`, scan contiguous buffered spans, reuse
   field storage and test coalesced header/body writes. Preserve exact
   consumed offsets, partial writes, framing, EOF, limits, TLS verification
   and task API transaction behavior. Repeat loopback, then test with
   a separate client host and enough events for meaningful tails.

## 0.9.0-dev.7 · Binary size and deployment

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
