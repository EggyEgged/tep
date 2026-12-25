# Ownership and buffer construction

[Every comparison](RESULTS.md) · [Main sweep](../README.md) · [Compiler proofs](../../../../docs/performance/LLVM_OPTIMIZATIONS.md)

These matched tests separate the cost of ownership operations from other
compiler changes. The [removal kernel](../../tep/removal.tep) fills a
vector, exposes the initialized data to the external observer, then either
truncates it or drains it with a checked, weighted checksum. The
[construction kernel](../../tep/construction.tep) repeatedly builds
eight-word vector literals or copies variable-length UTF-8 spans into
fresh strings. Each record crosses the same observer boundary. The
library group exercises the existing binary heap and sort/dedup workloads.
Every interval includes initialization, observation, computation and
ordinary destruction. These two-version probes are separate from the
seven-implementation competition.

## Combined compiler results

The [final confirmation](../../results/linux-x64-dev3/integrated-ownership.json.gz)
compares the frozen dev.2 and dev.3 release drivers. It covers 36 rows,
1,728 untimed correctness checks, five code placements per row and 20
randomized rounds per placement. These medians are in µs per complete
call at the original placement. Each ratio divides dev.2 by dev.3.

| Work | N | Portable dev.2 → dev.3 | Ratio [interval] | Native dev.2 → dev.3 | Ratio [interval] |
|---|---:|---:|---:|---:|---:|
| Build then truncate | 4096 | 10.801 → 0.635 | 17.01 [12.44, 21.87] | 10.469 → 0.479 | 21.87 [18.67, 26.25] |
| Build then drain | 4096 | 14.364 → 2.875 | 5.00 [4.65, 5.35] | 14.583 → 2.704 | 5.39 [5.17, 5.77] |
| Eight-word literals | 1024 | 45.202 → 6.417 | 7.04 [6.71, 7.31] | 45.338 → 6.545 | 6.93 [6.77, 8.36] |
| String.from | 1024 | 11.290 → 11.422 | 0.99 [0.92, 1.05] | 11.365 → 10.016 | 1.13 [1.05, 1.26] |
| Binary heap | 1024 | 50.546 → 46.681 | 1.08 [0.97, 1.17] | 54.905 → 45.764 | 1.20 [1.12, 1.29] |
| Sort and deduplicate | 1024 | 28.482 → 28.295 | 1.01 [0.91, 1.20] | 19.746 → 17.840 | 1.11 [0.98, 1.19] |

The first three improvements held at all sizes and placements. The
large truncate gain combines two changes. A single capacity guard lets
LLVM fill four words per loop with two SSE2 stores or sixteen words with
four AVX2 stores on this host. After observation, the unused suffix of
these non-dropping elements can be discarded in constant time. The
portable case retired 227,701 → 11,636 instructions. The drain still
executes its checked weighted sum, retiring 315,758 → 60,780.

Across all 180 comparisons, 132 intervals favored the final build and
48 overlapped equality. Of the 30 sort/dedup comparisons, 24 overlapped
equality. The changes reduced the instruction count on the original
link at N=1024, but timing depends on placement. See the isolated
regressions below. Allocation request counts and sizes at the census
seed agreed for all 36 rows. These comparisons share the same host
and inputs. They do not represent 180 independent workloads.

## Reproduce the combined compiler run

Use a Linux x86-64 checkout with the [dev.2 snapshot](../README.md)
and the release candidate. Choose a physical core. The probe acquires
the same exclusive timing lock as the main sweep. Give each run a new
output directory. Run from the repository root.

```bash
lab=benchmarks/v09/dev3
python3 -B "$lab/loops.py"
cargo test --locked -p tep_llvm --test vector_removal
python3 -B "$lab/removal/probe.py" target/dev3/local-removal --cpu 4 --trials 20
python3 -B "$lab/removal/summary.py" target/dev3/local-removal/removal.json.gz
```

To check the archived trials without rerunning the benchmarks, use
[summary.py](summary.py) from the repository root. It validates placement
addresses, build consistency, workload coverage, checksums and sample
counts. It also recomputes the median, interval and direction from raw
trials before writing each comparison.

```bash
p=benchmarks/v09/results/linux-x64-dev3
r=benchmarks/v09/dev3/removal
python3 -B "$r/summary.py" "$p"/{integrated-ownership,removal,option-tag,vec-clone-pilot,construction,literal-ssa}.json.gz \
    | cmp - "$r/RESULTS.md"
```

The [loop differential](../loops.py) checks [ordinary tep](../loops.tep)
against both the old compiler and independent Python arithmetic.
The [C driver](../loops.c) supplies scalar arguments, traces allocation
requests, and can fail a specified request. It wraps both malloc and realloc
because Clang can simplify realloc of a null pointer. The oracle checks
the full event stream for [495 loop inputs](../../results/linux-x64-dev3/loops.json),
including successful pushes reported at the end, errors returned by
try_push, allocation sizes and prints before a panic. Both binaries
must agree exactly on the first panic site, including column. The
[first run](../../results/linux-x64-dev3/loops-first.json) covered
167 fixed inputs and 256 seeded cases. Those cover empty and inverted
ranges, tails through 16,385, nonzero starts, signed and unsigned
limits, skipped and failed shifts, invalid indices, multiplication
followed by a mask, and competing arithmetic, indexing and allocation
failures. The [invariant branch experiment](../../results/linux-x64-dev3/loops-unswitch.json)
and the final run add 72 cases covering both invariant and changing
branches with side effects and failures before, within or after the
branch. The oracle requires at least one versioned loop.

An additional 288 inputs exercise a reserve followed by an exact
scalar copy. The test requires one bulk append in generated IR and
checks all returned values, length and capacity against both references.
It varies empty slices at the beginning, middle and end of the source,
nonzero offsets, empty and populated destinations, exact fit, spare
space, growth and impossible sizes. Failing the first or second request
tests the original allocation and reserve sites independently. The
pre-copy length and capacity are printed first, so moving the reserve
failure earlier is observable. Both compilers agreed on 144 successful
copies and 144 allocation failures.

The [Rust integration tests](../../../../compiler/tep_llvm/tests/vector_removal.rs)
also check overlapping suffix movement, zero-sized types with destructors,
aligned owners, generic moves, empty pops and storage independence.

## What changed at each step

All times below are median µs per call on one i5-13420H, with the
original link and 60 trials. Each row compares separately built variants.
Use the [combined results](RESULTS.md) for the cumulative effect. The
standalone compiler variants are debug Rust builds. Their generated
programs use the same release code generation, opt verification and
Clang O3 as the normal sweep. The recorded build times include
debug-compiler overhead and give no reliable estimate of release
compiler latency.

| Experiment | Profile | N | Before | After | Speedup | Retired instructions |
|---|---|---:|---:|---:|---:|---:|
| Truncate after construction | portable | 4096 | 11.083 | 2.239 | 4.95× | 236,101 → 45,419 |
| Weighted pop drain | portable | 4096 | 14.311 | 4.423 | 3.24× | 315,758 → 102,755 |
| Binary heap | portable | 1024 | 50.438 | 43.312 | 1.16× | 452,649 → 377,913 |
| Sort and deduplicate | native | 1024 | 19.566 | 26.741 | 0.73× | 278,454 → 247,713 |
| Separate Option tag, rejected | portable | 4096 | 4.534 | 4.582 | unclear | 102,755 → 78,176 |
| Fill fresh vector literals | portable | 1024 | 44.987 | 6.916 | 6.51× | 670,762 → 149,546 |
| String.from | portable | 1024 | 11.231 | 11.262 | unclear | 208,607 → 161,502 |
| String.from | native | 1024 | 11.477 | 10.423 | 1.10× | 207,583 → 160,478 |
| Keep literal data pointer in SSA | portable | 1024 | 6.779 | 6.421 | 1.06× | 149,546 → 140,329 |

1. [Direct extraction](../../results/linux-x64-dev3/removal.json.gz) removes
   the scratch value and generic remove call. Pop uses the same guarded
   extraction as next_back with a start of zero. Indexed removal checks
   the index before shortening the live prefix, captures the returned
   value, and moves either a disjoint last element or a potentially
   overlapping suffix. The latter uses memmove. No move runs for the
   last element. A zero stride still transfers exactly one owner. With
   no destructor, LLVM reduces Vec[usize].truncate from an 82-byte
   loop to 11 bytes in the portable object. The linked BinaryHeap.pop
   shrinks from 427 to 379 bytes and Vec.dedup_by from 382 to 322.
   Sort/dedup timings reversed with 144 bytes of unreachable padding.
   Native N=1024 branch misses rose from 551 to 1,497 despite fewer
   instructions. The variation precludes a placement-independent win.
2. A [separate Option tag](../../results/linux-x64-dev3/option-tag.json.gz)
   kept the payload phi but derived the tag directly from the branch
   condition. It removed instructions without accelerating the weighted
   drain. The constructor loop and dependent, checked arithmetic remained.
   One native placement regressed. The change was dropped.
3. [Fresh allocation](../../results/linux-x64-dev3/construction.json.gz)
   already proves capacity and a valid stride product. The emitter copies
   the initialized inputs directly instead of crossing a runtime boundary
   for every append. It keeps the allocation and its error guard. A
   [preliminary Vec.clone control](../../results/linux-x64-dev3/vec-clone-pilot.json.gz)
   still ran user-level per-item Clone. Its direction varied by placement.
   The pilot archive includes that source and model. The main clone
   measurement uses String.from to exercise the actual bulk-copy intrinsic.
4. [One SSA data pointer](../../results/linux-x64-dev3/literal-ssa.json.gz)
   removed repeated header loads after each literal slot write. Each
   input is already evaluated. Raw byte copies preserve padding and
   the compiler publishes length once. The original capacity remains
   intact, including zero-sized element handling. The portable construction
   dispatcher shrank from 1,026 to 699 and then 660 bytes. All three
   versions still request 1,024 allocations totaling 65,536 bytes.

The minimum work of discarding a non-dropping suffix is one length test
and at most one store. The optimized function reaches that form.

```asm
cmpq %rsi, 8(%rdi)
jbe  done
movq %rsi, 8(%rdi)
done:
retq
```

A 4096-word construction must still write 32 KiB, and the weighted drain
must read it. At an illustrative hot 64 bytes/cycle and 4.6 GHz this
costs at least 0.11 µs for the writes or 0.22 µs for both. Even one
dependent checksum addition per cycle alone budgets 0.89 µs. These
optimistic partial estimates omit checked arithmetic, allocation and
observation. Literal initialization writes the same 64 KiB as the second
budget, with over a thousand separate allocation, observation and release
calls. The next bottlenecks are constructing the input and crossing the
allocator boundary. Eliminating those calls needs stronger proof about
failure and identity.

## Costs that remain in generated library code

The following diagnostics use the [first seven-way sweep](../../results/linux-x64-dev3/first.json.gz),
portable profile, first size, 60 rounds. Each entry is a median in
µs for the same work in [tep](../../tep/library.tep),
[C](../../c/library.c) and [Rust](../../rust/library.rs). The last two
columns give measured tep retired instructions and cycles **per item**.
The [full report](../../reports/linux-x64-dev3/REPORT.md) covers the
final build and uncertainty at every size.

| Kernel | N | tep | GCC | Clang | Rust | Instructions | Cycles |
|---|---:|---:|---:|---:|---:|---:|---:|
| Direct | 32768 | 52.40 | 34.95 | 52.39 | 52.42 | 7.50 | 6.04 |
| Function pointer | 32768 | 52.52 | 35.03 | 52.85 | 52.84 | 12.00 | 6.05 |
| Specialized trait | 32768 | 35.05 | 43.58 | 35.05 | 35.01 | 7.50 | 4.05 |
| Dynamic trait | 32768 | 43.84 | 43.59 | 43.70 | 43.79 | 13.00 | 5.04 |
| Capturing closure | 32768 | 35.01 | 43.58 | 35.01 | 35.01 | 7.50 | 4.02 |
| Enum match | 8192 | 16.61 | 12.33 | 14.48 | 14.77 | 39.01 | 7.67 |
| Option and Result | 8192 | 11.33 | 8.91 | 16.68 | 16.71 | 24.87 | 5.21 |
| Box and drop | 1024 | 18.96 | 13.70 | 13.33 | 18.04 | 349.98 | 69.78 |

**Specialization and calls.** The specialized trait and capturing
closure compile into identical four-way unrolled arithmetic in
`tep.calls`. Both keep the seed in a register with zero allocations.
Each step needs the previous result. The shift and XOR feed two
parallel operations, adding the seed and shifting left five places,
then a final addition. At one cycle per operation the dependent path
is four cycles, or 131,072 cycles for this loop, close to the measured
132,585 cycles for specialization. Clang and Rust have the same
sequence. GCC's scalar version adds the seed after the product.

The constant-offset version is slower even after LLVM inlines the
direct call. In the linked code the core sequence ends as follows,
with the XOR result in `%rax`.

```asm
# tep, Clang and Rust
mov %rax,%rcx
shl $5,%rcx
add %rcx,%rax
add $17,%rax

# GCC
mov %rax,%rdx
shl $5,%rdx
lea 17(%rax,%rdx,1),%rax
```

The final two adds form a longer dependency than the single LEA on
this host. GCC retires nine instructions per step yet measures 4.03
cycles. The separate function pointer and dynamic trait loops hoist
method selection but retain one indirect call per item. The direct and
indirect constant-offset paths have very similar times. Eliminating the
indirect call alone leaves the arithmetic dependency. Proving the
complete target set, then cloning loops for a small set of known
callees, would also require preserving the empty case and every
callback effect.

**Tagged values.** Linked `tep.outcomes` is 244 bytes. The Option
and Result producers inline and disappear into a divisibility test,
two arithmetic paths and checked additions. There are no stack payload
stores in the loop. The three-way event case is more expensive.
`tep.events` is 392 bytes. After classifying the remainder, it
reconstructs a register tag and tests it again before using the
payload. The pair path still branches on product overflow. Exposing
the producer's branch directly to the consumer is a candidate for
typed control-flow simplification, provided the transformation also
preserves moves, drops and the first failure location.

**Owning pointers.** All four implementations make 1,025 allocation
requests for 1,024 separately owned values and a pointer array. The
tep loop calls the opaque `tep_rt_box` helper with a source slot,
checks capacity, and stores one pointer. The consuming loop loads the
payload through that pointer, checks the sum and destructor condition
and calls `tep_rt_free`. Clang's C path uses 306 instructions per item.
Removing the separate allocations would need an escape and failure
proof. A narrower next experiment is constructing directly into a
successfully allocated slot while retaining each request.

For a local sweep, inspect the linked symbols in the candidate and
control directories. Adjust run names to match your checkout.

```bash
b=target/v09/runs/local-native/portable-library/tep/bench
c=target/v09/runs/local-controls/portable-library
for name in first calls events outcomes owners; do
    objdump --no-show-raw-insn --disassemble="tep.$name" "$b"
done
for compiler in gcc clang; do
    objdump --no-show-raw-insn --disassemble=first "$c/$compiler/bench"
done
objdump -C --no-show-raw-insn --disassemble=library::first "$c/rust/bench"
```

## Reproduce the individual compiler changes

The four small patch files preserve the experimental variants. Apply them
only in a fresh copy of the dev.2 source. First build the
[removal driver](../../results/linux-x64-dev3/removal.patch.gz).
Use that as the base for the independent
[option-tag experiment](../../results/linux-x64-dev3/option-tag.patch.gz)
and for [construction](../../results/linux-x64-dev3/construction.patch.gz).
The final [literal-ssa patch](../../results/linux-x64-dev3/literal-ssa.patch.gz)
builds on construction.
The commands below exclude the rejected option change.

```bash
set -eo pipefail
archive=$PWD/benchmarks/v09/results/linux-x64-dev3
work=$(mktemp -d)
cp -R target/dev3/dev2 "$work/src"
chmod -R u+w "$work/src"
for step in removal construction literal-ssa; do
    gzip -dc "$archive/$step.patch.gz" | (cd "$work/src" && git apply --no-index -)
    cargo build --locked --manifest-path "$work/src/Cargo.toml" --target-dir "$work/build" -p tep
    cp "$work/build/debug/tep" "$work/$step"
done
driver=benchmarks/v09/dev3/removal/probe.py
python3 -B "$driver" "$work/run1" --cpu 4 --groups removal library \
    --candidate "$work/removal" --candidate-root "$work/src"
python3 -B "$driver" "$work/run2" --cpu 4 --groups construction \
    --base "$work/removal" --base-root "$work/src" \
    --candidate "$work/construction" --candidate-root "$work/src"
python3 -B "$driver" "$work/run3" --cpu 4 --groups construction \
    --base "$work/construction" --base-root "$work/src" \
    --candidate "$work/literal-ssa" --candidate-root "$work/src"
```

All use the same runtime. Each trial launches a new process, warms it
twice, and times a fixed batch using CLOCK_MONOTONIC. Every placement and
implementation gets the same seed within a randomized round. The first
seed is 913, followed by varied seeds. Seed 90317 controls order and
input variation. The standalone checks include 64 random and eight
boundary cases per workload and implementation. The extra links prepend
unreachable 64, 144, 256 or 512 byte sections. The probe checks that
the five linked entry addresses differ. Code and input generation stay
identical within each variant.

The sign intervals use the original [harness](../../harness/measure.py)
99% marginal median bounds. The ratio interval divides opposite endpoints,
giving at least 98% joint coverage for each pair under stable independent
sampling. There is no correction across the full table. The raw archives
retain medians, tails, cold calls, RSS, setup build observations, binary
sizes and grouped user-mode cycles, instructions, branch misses and cache
misses when scheduled. One separate census at seed 913 measures direct
allocation requests. Time and retirement are per call.
