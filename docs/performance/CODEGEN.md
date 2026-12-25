# What changed in the generated code

[Checkpoint](DEV3.md) · [Proofs](LLVM_OPTIMIZATIONS.md) · [Linked loops](../../benchmarks/v09/reports/linux-x64-dev3/REPORT.md) · [Build and profile](../../benchmarks/v09/dev3/README.md)

## Vector addition, 4,096 doubles

The [tep program](../../benchmarks/v09/tep/compute.tep) constructs two
vectors from runtime inputs, adds into the first, exposes the initialized
bytes to an external observer, sums in source order and drops both.
The [C](../../benchmarks/v09/c/compute.c) and
[Rust](../../benchmarks/v09/rust/compute.rs) programs run the same workload.
The observer rules out folding the result into the checksum. A timed call
includes setup, growth decisions and cleanup. A claim about a single
floating add would misdescribe this benchmark.

Before editing, a fresh portable run on CPU 4 with 20 trials measured
9.859 µs in dev.2, 6.868 in GCC, 6.982 in Clang and 6.964 in Rust. Dev.2
retired 173,334 instructions, compared with 70,760 in Clang. Sampling
three runs found 805 of 1,204 samples in `tep.doubles` and 395 in
`compute`. The addition itself was already vectorized. The first place
to remove work was initialization.

Two 32 KiB buffers cost two allocations. The minimum logical traffic
for materialized inputs, in-place addition and a separate checksum is
64 KiB of initialization, 64 KiB read plus 32 KiB written during the add,
and 32 KiB read for the checksum. At a hypothetical sustained 64 B/cycle
and 4.6 GHz this alone takes 0.668 µs. Even a one-cycle dependency
would put 4,096 ordered adds at 0.890 µs. These **partial estimates**
overlap. They omit real add latency, conversion, scheduling, write
allocation, allocator calls and variable frequency. The measured
6.457 µs represents about 30.5 GB/s of logical traffic. Hardware cache
misses do not measure DRAM bandwidth or prove residency in a specific cache.

### Linked initialization loop

Portable dev.2 starts the hot loop at 0x2760. Its 67 bytes contain 19
instructions for one element. The scalar conversion and write include

```asm
shr       r13d, 0xb
movzx     eax, r13w
xorps     xmm0, xmm0
cvtsi2sd  xmm0, eax
mov       rax, QWORD PTR [rsp]
movsd     QWORD PTR [rax+rbx*8], xmm0
inc       rbx
mov       QWORD PTR [rsp+0x8], rbx
```

The back edge also tests the next product, the addition carry and the
capacity before continuing. The dev.3 guard checks the complete unsigned
range and available capacity once. Its hot block at 0x25f0 is 48 bytes
and handles two doubles in twelve instructions.

```asm
movdqa    xmm4, xmm1
paddq     xmm4, xmm0
psrlq     xmm4, 0xb
pshufd    xmm4, xmm4, 0xe8
pshuflw   xmm4, xmm4, 0xe8
punpcklwd xmm4, xmm2
cvtdq2pd  xmm4, xmm4
movups    XMMWORD PTR [rsi+rdi*8], xmm4
add       rdi, 2
paddq     xmm1, xmm3
cmp       rax, rdi
jne       0x25f0
```

The updated induction carries a product directly. The mask lets LLVM
pack two known-range values before conversion. Native builds use AVX2
`vpaddq`, `vpermd`, shifts, blends and four `vcvtdq2pd` groups per
16-element iteration. Unaligned moves are legal at the input alignment.
A checked scalar path is still present. The portable helper actually
grew from 381 to 592 bytes. Its fixed prologue uses 104 bytes in both
builds. Smaller hot code and larger total code can coexist.

### Linked add and aggregate counters

The following are **static** measurements of compact add loops in the
portable links and of the dispatcher that contains them. Register
allocation and the amount of inlining vary across tools.

| Compiler | Start | Loop bytes | Instructions | Doubles/step | Dispatcher bytes | Fixed prologue bytes |
|---|---:|---:|---:|---:|---:|---:|
| dev.2 | 0x5090 | 54 | 11 | 4 | 9,801 | 216 |
| dev.3 | 0x5760 | 54 | 11 | 4 | 12,892 | 264 |
| GCC | 0x3e02 | 30 | 7 | 2 | 9,866 | 376 |
| Clang | 0x35e0 | 54 | 11 | 4 | 23,641 | 344 |
| rustc | 0xdfc6 | 56 | 11 | 4 | 21,922 | 344 |

The tep and Clang loops have two packed adds with four unaligned loads
and two stores. Native dev.3 does four 256-bit adds using memory operands
in an 86-byte loop. Its unrolled add shape already existed in dev.2.
The additional native win comes largely from the work leading up to it.
A strict dot product and the final checksum still depend on the ordered
accumulator. Fusing or reassociating terms can change the result.

| Portable | µs/call | Cycles | Instructions | IPC | Branches¹ | Mispredictions | Cache misses |
|---|---:|---:|---:|---:|---:|---:|---:|
| dev.2 | 9.493 | 35,710 | 173,337 | 4.85 | 34,485 | 4.61 | 0.03 |
| dev.3 | 6.457 | 24,095 | 66,839 | 2.77 | 5,813 | 4.56 | 0.01 |
| GCC | 6.825 | 25,705 | 107,082 | 4.17 | 12,432 | 4.21 | 0.01 |
| Clang | 6.949 | 26,098 | 70,762 | 2.71 | 5,780 | 4.42 | 0.01 |
| Rust | 6.936 | 26,079 | 70,801 | 2.72 | 5,793 | 4.22 | 0.01 |

¹ Retired branches come from a separate 20-round diagnostic group
using the same kernel objects and 300 calls per batch. All other columns
use the 60-round sweep. Miss counts below one are per-call batch averages.
Dev.2 had many predictable branches. Removing work lowered both IPC and
elapsed cycles. On the native link, cycles fell from 33,370 to 15,386 and
instructions from 157,838 to 24,626.

The [separate diagnostics](../../benchmarks/v09/results/linux-x64-dev3/codegen.json.gz)
include LLVM remarks, selected machine code and counters. In the portable
compute module the number of successful vectorization remarks rose from
1 to 10. Clang C produced 36. Rust's remark format and compilation unit
differ. Static alloca sites in optimized tep IR fell from 34 to 33, but
overflow calls rose from 127 to 144 and assembler spill annotations from
40 to 51. Extra guarded and fallback blocks cost space. These counts
describe the entire module, including cold paths. A 100-iteration
`llvm-mca -mcpu=alderlake` model, with jumps removed, estimates 2.7
cycles per old block and 1.8 per new **two-element** block. This
scheduler estimate excludes branch prediction, memory misses and the
surrounding work. The measured reduction in complete-call cycles is 32.5%.

## Repeated experiments

[Raw development trials and samples](../../benchmarks/v09/results/linux-x64-dev3/progression.json.gz)
include the six-case pre-edit check, stage results, unselected experiments
and independent inputs. Stage compilers used an isolated debug Rust build
to emit release IR. Each compute stage checked 91 oracle inputs and used
20 shuffled trials with approximately 2 ms batches. The previous stage
was remeasured in the same run. Absolute times across runs can drift.
Ratios between stages should use the paired run.

| Experiment | Local hypothesis | Measured portable effect, µs | Interpretation |
|---|---|---|---|
| Keep a local header off the growth call | Avoid repeated loads and spills per push | Add 10.381 → 8.601 | Three fewer instructions per insertion. Fresh length is zero. |
| Check lengths, capacity and arithmetic before the loop | Remove most remaining construction branches | Add 8.586 → 8.449, matrix 3.588 → 1.546 | Matrix indexing benefited. A call still hid the product in vector initialization. Transposed matrix slowed from 1.555 to 1.746. |
| Summarize a tiny scalar helper | Expose the product's input range | Add 8.455 → 7.090 | About 71k instructions. Resampling still found 768 of 1,339 samples in construction. |
| Route the slow latch directly to its original test and allow a pure arithmetic helper alone | Avoid repeat proofs and unlock modular reductions | Integer reduction 18.731 → 12.610 | Vector add barely changed. Matrix resampling located 207 of 252 samples in the dispatcher. |
| Carry one exact product | Replace repeated multiplication without adding broad loop pressure | Add 7.122 → 6.499, dot 6.361 → 5.839, reduction 12.089 → 8.481 | A separate 60-round IR experiment favored recurrence, 7.079 → 6.557. Narrowing instead took 7.065 and was rejected. |
| Specialize an invariant integer branch | Remove the sequential scan's dispatch | Sequential 49.124 → 45.351, random 58.839 → 69.836 | Rejected. Sequential retired 611k instead of 1,135k instructions, yet kept its costly recurrence. Other paths paid more. |

The product is chosen only for an exact induction multiplied by a
nontrivial literal. The masked or shifted value is never treated as that
induction. A second recurrence could increase register pressure. The
transposed matrix still pays the swap pass, and the fast version of a
short inner loop can spend a substantial fraction in guards. Further
tiling must preserve the order of both cell and final accumulation.

## Prepared data and ownership

The [slice experiment](../../benchmarks/v09/dev3/reduction/sum.tep)
separates initialization, independent reference, warmup and measured
calls. Its widened i32 sum uses SSE2 unpack and `paddq` on the portable
path. AVX2 uses four independent groups of `vpmovsxdq` and `vpaddq`
per 16 integers. A tail handles the remainder. Each comparison has the
same data, varied 4-byte offsets and runtime seeds. The 16 KiB set fits
in L1. The 64 MiB set exceeds this host's last-level cache.

| Profile and size | dev.2 µs | dev.3 µs | GCC µs | Clang µs | Rust µs |
|---|---:|---:|---:|---:|---:|
| Portable 4,096 | 1.120 | 0.569 | 0.544 | 0.572 | 0.570 |
| Native 4,096 | 1.117 | 0.281 | 0.411 | 0.276 | 0.277 |
| Portable 16,777,216 | 5,758 | 4,361 | 4,050 | 4,269 | 4,303 |
| Native 16,777,216 | 5,833 | 3,565 | 3,638 | 3,319 | 3,395 |

The native 64 MiB median implies 18.8 GB/s of useful input. The speedup
falls from about 4× to 1.64×. That is consistent with increased memory
cost. There was no direct memory-controller bandwidth measurement.
[All four sizes](../../benchmarks/v09/results/linux-x64-dev3/reduction.json.gz)
retain initialization times and individual calls. The large working set
uses 20 trials. Avoid ranking the small differences in that group.

The [ownership experiments](../../benchmarks/v09/dev3/removal/README.md)
separate construction from extraction and repeat the integrated build.
The largest wins combine cheaper initialization with removal of calls
per element. A vector of plain integers can truncate by changing its
logical length. A vector with destructors must still visit and drop
each removed element. The compiler keeps the element type and cleanup
semantics visible. A pure reserve followed by scalar slice copies can
use one checked append. See the [proof details](LLVM_OPTIMIZATIONS.md).

## Host objects with source locations

The competition exports IR and verifies it before Clang compiles it.
An audit of the CLI exposed a separate path. Earlier in development,
requesting DWARF also disabled loop versioning. The result of an
ordinary host release build could therefore be a scalar sum even
when the exported IR vectorized. The driver now passes the optimization
policy separately from the debug information flag. The
[object test](../../tools/tep/tests/optimization.rs) checks both the
instructions and the DWARF.

For the [slice reduction](../../benchmarks/v09/dev3/reduction/sum.tep),
the portable host object now has this excerpt inside `wide_sum`.

```asm
punpckldq xmm2,xmm4
paddq     xmm0,xmm2
pxor      xmm2,xmm2
pcmpgtd   xmm2,xmm3
punpckldq xmm3,xmm2
paddq     xmm1,xmm3
add       rdx,0x10
cmp       rcx,rdx
jne       0xb0
```

It accumulates four sign-extended integers per iteration. The native
object uses `vpaddq`. The overflow edge with `jo` remains available
on the original path. In the same portable object, `ordered_dot`
unrolls four multiplications while preserving the scalar addition
dependency. To inspect the output on another host, use

```sh
target/release/tep build benchmarks/v09/dev3/reduction/sum.tep --lib --release \
  --emit obj -o target/dev3/sum.o
llvm-dwarfdump --verify target/dev3/sum.o
objdump -d -Mintel --disassemble=wide_sum target/dev3/sum.o
```

## Hash table regression

At 2,048 entries the portable hash set went from 34.795 to 56.635 µs
in the main sweep. Instructions hardly changed, from 327,962 to
327,969. Cycles rose from 131,404 to 212,462 and branch misses from
1,092 to 3,068. The native build moved in the opposite direction,
34.168 to 27.784 µs, with 1,087 to 549 misses and 128,847 to 104,263
cycles.

The 536-byte insert routine moved from 0x4bc0 to 0x4b60 portable and
from 0x4d20 to 0x4cb0 native. Its code matched after normalizing
addresses. The inlined lookup loop in the library dispatcher moved
from 0xce45 to 0xcc32 portable and 0xd1a3 to 0xcf22 native. Its 45
non-padding instruction mnemonics matched, with changes in register
assignment and stack slots. A separate [placement experiment](DEV3.md#placement-and-input-sensitivity)
holds the batch count fixed across builds. It can test sensitivity to
relocation, but cannot distinguish all effects of instruction addresses,
branch history and surrounding code.
