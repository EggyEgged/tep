# Numeric, algorithmic and storage kernels

The [case table and independent oracle](../harness/compute.py) cover 33
workloads. Compare the [tep](../tep/compute.tep), [C](../c/compute.c) and
[Rust](../rust/compute.rs) implementations on a 64-bit host. Each call
receives a case ID, a length between zero and four times that case's base
size, and a seed in 1…65535. The driver fixes the timed seed at 913.
The ABI is private to the harness. The C implementation relies on these
length limits for indexing, allocation sizes and sums.

Inputs generated inside a kernel, their allocations, explicit transfers,
checksums and teardown all count toward that invocation. For example,
`dot_product` includes building two arrays. A timing from this suite cannot
be used as the cost of an isolated floating-point instruction. An external
observer in the harness consumes pointers to initialized data without
retaining them. It keeps allocations, copies and completed output arrays
visible across the optimizer boundary.

## Contracts

* IDs 0–10 and 32 cover a wrapping integer recurrence, a binary64 logistic
  map, materialized vector addition, dot product, ordinary and transposed
  matrix multiplication, integer reduction, midpoint integration, Horner
  evaluation, Mandelbrot escape counts, a symplectic Euler oscillator and
  four rotating modular 32-bit lanes. The transposed matrix variant includes
  the transpose in its cost and computes the same row-major sum of cells.
  The size for matrices and Mandelbrot is the side length. Mandelbrot uses
  at most 48 iterations per pixel.
* Inputs to the floating-point kernels are finite. Consume binary64 bit
  patterns directly, xor both state variables for the oscillator and sum
  integer counts for Mandelbrot. Preserve evaluation order and disable
  contraction in C. The matrix oracle reduces columns and rows independently
  using Python integers. Even the largest total is bounded by
  `64³ × 65535² < 2⁵³`. The bit comparison is exact on this domain. These
  cases make no claim about NaN payloads, subnormal modes or transcendental
  functions.
* IDs 11–19 and 31 cover in-place heapsort, lower-bound and linear search,
  breadth-first traversal, weighted shortest paths on a directed acyclic
  graph, depth-first traversal of an implicit binary tree, a four-byte
  substring scan, Levenshtein distance and stable filtering. The searches
  execute 64 queries. ID 31 forces all misses in the sorted array of even
  keys. The ASCII scan finds `abcd` 92 times at N = 8192 and seed 913.
  Independent references use sorted values, lookup tables, Dijkstra's
  algorithm, bit lengths for tree depth and a full edit-distance table.
* IDs 20–23 and 30 exercise repeated 32-byte and 256-KiB capacity requests,
  geometric byte growth, zero-initialized 16-byte arena slots aligned to 8
  bytes and heterogeneous allocation churn. Each capacity request publishes
  the one byte it initializes. These rows measure allocation and release,
  with no obligation to fault in every page. Churn replaces the even slots
  with larger ones while keeping the odd slots live. Allocation counts and
  requested bytes can reveal growth policy. They do not identify allocator
  fragmentation or live heap size. The arena compares `std.memory.Arena`
  to contiguous fixed-stride storage in C and Rust. All three sum every
  initialized byte.
* IDs 24–29 cover eight transfers or fills, sixteen sequential scans,
  indirect random reads, a dependent chain of indices and a 256-byte
  stack histogram with wrapping counters. Sattolo's shuffle makes one
  cycle, including for non-power-of-two sizes. Every index participates
  once per scan. Setup, shuffling and checksums are included. The histogram
  exposes fixed stack storage. It does not measure stack high-water usage.

## Inspection of 0.8

For a machine-code comparison use the saved `bench.s` files from the
harness. To reproduce the preliminary portable inspection in fresh storage
from the repository root, run the following commands.

```sh
work=$(mktemp -d)
src=benchmarks/v09
target/v09/baseline/release/tep build "$src/tep/compute.tep" \
  --release --lib --emit ir > "$work/tep.ll"
opt -passes=verify -disable-output "$work/tep.ll"
for lang in tep clang
do
    file="$work/tep.ll"
    if [ "$lang" = clang ]; then file="$src/c/compute.c"; fi
    clang -O3 -ffp-contract=off -Rpass=loop-vectorize \
      -Rpass-missed=loop-vectorize -c "$file" -o "$work/$lang.o" \
      2>"$work/$lang.remarks"
    objdump -dr -M intel "$work/$lang.o" > "$work/$lang.s"
    clang -O3 -ffp-contract=off -S -emit-llvm "$file" -o "$work/$lang.opt.ll"
done
gcc -O3 -ffp-contract=off -S "$src/c/compute.c" -o "$work/gcc.s"
rustc -O --edition 2024 --crate-type lib -C panic=abort -C codegen-units=1 \
  --emit=asm,llvm-ir "$src/rust/compute.rs" --out-dir "$work"
```

On the i5-13420H, Clang 23 emitted **one** successful loop-vectorization
remark and 49 `loop not vectorized` remarks for the tep module. The C
module produced 36 and 44 respectively. These are counts of optimization
remarks. Inlining, unrolling, specialization, imported helpers and the
explicit vector case prevent interpreting the counts as comparable source
loop percentages. Two packed `fadd <2 x double>` instructions occur in
each optimized LLVM module, including Rust. Scalar ordered dot-product
accumulation is expected under these contracts.

* In `tep.doubles`, each pushed floating value spills to the stack for
  `tep_rt_append` even after capacity reservation. Constructing the two
  vectors at N = 4096 crosses this boundary **8192 times** before the add
  or dot loop. The generic append in `runtime/buffer.inc` repeats capacity
  checks and copies an element. The generated loop also guards overflow
  during input construction. The matched competitors write directly to the
  allocated arrays and can vectorize more of the initialization.
* The portable `simd_u32x4` path in tep IR explicitly contains
  `mul <4 x i32>`, a rotating `shufflevector` and `add <4 x i32>`.
  Portable tep, Clang and GCC lower each update to two SSE2 `pmuludq`
  instructions plus shuffles, packing and addition. Portable rustc chooses
  scalar `imul` instructions with four independent lanes and two updates per
  loop. With `-march=native` or Rust's `-C target-cpu=native`, all four emit
  `vpmulld`, `vpshufd` and `vpaddd` on 128-bit vectors. Wider instructions
  would require more independent lanes or different data dependencies.
* The static optimized 0.8 module contains 18 calls to `tep_rt_append`.
  The C and Rust modules also retain the `observe` calls and LLVM transfer
  intrinsics. The independent allocation census helps detect a benchmark
  accidentally reduced to a scalar answer.

## Estimated work budgets

Use 4.6 GHz, the host's advertised maximum, and an optimistic 64 B/cycle
cache transfer model. These are partial models. They exclude input
construction, allocation, dispatch, checksum overhead and cache misses
unless noted. They are neither measured sustained rates nor promises of
achievable speedups. Divide a corresponding median by the budget to see
how much total work remains to explain.

| Base workload | Modeled work | Estimated budget |
| --- | --- | ---: |
| Recurrence, 8192 updates | Four serial operations per update at one cycle each | 7.12 µs |
| Float recurrence, 4096 updates | Two serial multiplies per update at one cycle each | 1.78 µs |
| Add or dot, 4096 doubles | Ordered summation, optimistic one dependent add per cycle | 0.89 µs |
| Matrix, 16 × 16 | 8192 arithmetic operations at eight per cycle | 0.22 µs |
| Midpoint integral, 8192 points | One division per cycle before all other work | 1.78 µs |
| SIMD, 4096 rotations | Dependent packed multiply and add, one cycle each | 1.78 µs |
| BFS, 2048 vertices | 4096 edge examinations at one per cycle | 0.89 µs |
| Edit distance, 64 × 64 | 4096 dependent cell updates, one per cycle | 0.89 µs |
| Worst-case linear search, 1024 elements | 64 scans × 8192 B | 1.78 µs |
| Arena, 1024 slots | Write and scan 16 KiB | 0.11 µs |
| Eight 64-KiB copies | Read plus write 1 MiB in total | 3.56 µs |
| Eight 64-KiB fills | Write 512 KiB | 1.78 µs |
| Sixteen sequential scans, 4096 indices | Read 512 KiB | 1.78 µs |
| Sixteen dependent scans, 2048 indices | 32768 dependent loads assuming four cycles per hit | 28.49 µs |

## Ranked follow-up tests

1. **Remove the generic append call when capacity is known to suffice.**
   High confidence, broad impact, moderate risk. Inspect
   `compiler/tep_llvm/src/emit/alloc.rs`. Prove `len < cap` before writing
   and preserve the full growth path. Recheck ownership transfer,
   zero-sized elements, allocation failure and destruction ordering.
2. **Expose proven ranges to the optimizer.** High likely impact on
   reductions and data construction, higher engineering risk. Investigate
   loop versioning with a preheader proof for the checked arithmetic and
   length range. Retain the checked loop on the other branch, including
   original error order and locations. Compare emitted vector instructions
   and test boundary, empty and overflow cases.
3. **Specialize bulk copies of initialized contiguous data.** Moderate
   impact and risk. Verify non-overlap, length arithmetic and cleanup for
   all element types first. Check `llvm.memcpy`, `llvm.memmove` and
   `llvm.memset` lowering and the crossover for tiny transfers.
4. **Test tiling for larger matrices.** High confidence in lower
   strided traffic, uncertain benefit at these cache sizes. Compare the
   separate transposed and conventional rows first. Preserve scalar
   summation order, ragged tails and the full transpose cost.
5. **Study target-specific SIMD scheduling.** Lower portable benefit.
   Compare loop unrolling and scalar scheduling on the same four-lane
   recurrence. Do not enable native-only instructions in portable builds.

## Equivalence checks

The preliminary portable and CPU-native 0.8, Clang, GCC and Rust builds
each passed 1980 oracle cases. Per workload these comprised edge lengths
0, 1, 2, 7 and 31, the three measured sizes, 50 random lengths up to
`min(500, 4 × base)` and two boundary seeds at the base size. The input
generator used Python's `random.Random(20261225)`. Separate Clang C and
0.8 tep builds with LLVM address instrumentation, ASan, UBSan and leak
detection each passed the same 1980 cases. UBSan covers the C sources.
For a broader independent run with the current compiler and reference,
give a new run ID to the permanent harness.

```sh
python3 benchmarks/v09/harness/run.py --id compute-check \
  --groups compute --profiles portable native --fuzz 50 --verify-only
```
