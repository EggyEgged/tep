# Numeric conversion and interpolation in dev.5

[Study](DEV5.md) · [Pilot data](../../benchmarks/v09/results/linux-x64-dev5/format-pilots.json.gz) · [Regression fixture](../../tests/runtime/format_storage.tep)

The portable interpolation kernel makes a new string in each iteration
and gives its view to a checksum function. At 256 rows and seed 913, the
result contains 1,938 bytes across all iterations. The old code made 778
allocation requests totalling 4,716 bytes. Only one row must exist at a
time. No heap allocation is required for this lifetime.

## Allocation and conversion costs

The initial SIGPROF run located 925 of 1,968 samples in shared or
unsymbolized code, 421 in the caller, 349 in integer conversion and 219
in text appending. The first priority was bounded local storage, followed
by direct writes, then avoiding work specific to wide integers. Preallocating
a larger owned buffer for every interpolation ranked last. It would leave
one request per row and could change the result of `capacity()`.

The table uses a single shuffled pilot in the archive, `width-26`. The
15 batches each contain 1,000 verified calls after two warmups on CPU 2.
All figures are medians per 256 rows. The pilots overlap development work.
Use the [primary study](DEV5.md) for comparisons with other languages.

| Code | µs | User cycles | Instructions | Heap requests | Speedup over preceding step |
|---|---:|---:|---:|---:|---:|
| dev.4 | 10.642 | 39,954 | 182,560 | 778 | |
| Local buffer with existing formatting calls | 5.996 | 22,427 | 96,774 | 0 | 1.77× |
| Direct writes and literal stores | 2.481 | 9,317 | 52,339 | 0 | 2.42× |
| Separate wide conversion and digit count | 1.989 | 7,422 | 44,659 | 0 | 1.25× |

[LLVM lowering](../../compiler/tep_llvm/src/emit/format.rs) indexes
the checked MIR instructions that read or write each local. A temporary
must start at zero capacity. Each exclusive borrow must feed one bounded
append in the same basic block, with no back edge between construction
and append. Only literal text, integers, chars and booleans with default
formatting qualify. A final move into a single immutable local can share
the storage. Views and lengths leave the header private. A print borrow
may only feed one print. Both proven header owners skip deallocation.
Returning, storing, reassigning, mutating, observing capacity or leaving
the proven block with the header rejects this transformation. The normal
loan checker continues to enforce view lifetimes.

One entry-block slot covers every iteration. The example needs 42 bytes
for two 64-bit values and two punctuation bytes. The compiler limits
additional payload to 256 bytes per function before LLVM inlining. Async
bodies and freestanding targets keep their normal lowering. Field
expressions and custom Display methods retain their original order. A
developer building a larger output can call `out.push_display(value)`
to append directly. Integer writes use spare capacity when a worst-case
representation fits. Otherwise the buffer grows using the exact formatted
length as before.

The direct-write pilot still put 261 of 438 SIGPROF samples in
`tep_rt_decimal`. Linked x86-64 assembly saved registers for the 128-bit
case before it inspected the high word. Moving that path out of line and
writing backwards from the known width for longer integers cut another
7,680 instructions per batch invocation. The width estimate uses
`floor(bits × 1233 / 4096)`, which equals the integer part of
`log10(2^bits)` at every bit length 1–64. One comparison against a
power of ten resolves the last digit. In the next profile, 181 of 349
samples were in the converter, 167 in the caller. About 174 instructions
per row would require 29 cycles on an ideal six-wide machine. The
observed 29 cycles per row make this a useful budget for this particular
instruction stream. It is an estimate, sensitive to counter definitions.
Further progress requires cutting instructions in conversion or the
consumer's checked arithmetic.

## Decimal input and checked truncation

The 5.46× gap in the earlier plan predates the dev.4 decimal parser.
The archived dev.4 portable result at 256 items was already 2.860 µs
versus Rust's 2.933 µs. The dev.4 pilot put 272/507 samples in the
parser, 141 in its caller and 92 in shared or unsymbolized code.
The priorities were to extend the exact path, isolate the libc frame,
inspect redundant work in the caller, then consider locale caching.

At most 19 input bytes cannot overflow the unsigned decimal accumulator.
A mantissa up to 2^53 and a power of ten through 10^22 are both exactly
representable. A single multiply or divide gives the final rounding,
including signed zero. Larger mantissas, exponents and strings retain
the libc path with its own C locale. This keeps locale setup out of
ordinary conversions without retaining shared process state. The pilot
removed 4,352 instructions per 256 items but saved few cycles. The
follow-up had 98/507 samples in shared or unsymbolized code. Disassembly
showed a call to `trunc@plt` before a truncating conversion.

[Checked conversion](../../compiler/tep_llvm/src/emit/checked.rs) now
compares the original binary64 value against the open interval
(−2,147,483,649, 2,147,483,648). Binary32 uses an inclusive lower bound
of −2,147,483,648 because the preceding float is already outside the
interval. Ordered comparisons reject NaN and infinities. A select passes
zero to LLVM's `fptosi` for invalid input. No earlier rounding is needed.
In `trunc-28` the result retired 38,807 instructions against 44,439 for
dev.4. The follow-up placed all 468 samples inside the kernel and parser.
Clock variation in these pilots limits the interpretation of timings.

## Hosted floating-point output

The native default uses nine or seventeen significant digits with
`%g` spelling. Universal shortest output would change existing strings,
including the spelling of 0.1. The fast path handles integers in fixed
notation, preserving negative zero. On glibc it also handles multiples
of 1/512 when all digits fit and the locale uses a period. After removing
powers of two from the numerator, denominator 2^d gives exactly d digits
after the point. The smallest positive fraction is above 0.0001.
Rounding, scientific notation, special values and other decimal
separators still go to libc. Fixed precision is unchanged.

The [float pilot](../../benchmarks/v09/dev5/format_bench.c) reused a
64-byte buffer, consumed every output byte and included process startup.
Each run converted 250,000 seeded numbers. The optimize helper compared
stdout and measured nine trials after two warmups. Intervals are its
95% bootstrap intervals for the median speedup. These four diagnostic
rows are separate from the 516 comparisons.

| Input | dev.4 ms | dev.5 ms | Ratio | Interval |
|---|---:|---:|---:|---:|
| Whole numbers | 55.11 | 7.83 | 7.03× | 6.94–7.09 |
| Divided by 512 | 69.61 | 9.18 | 7.58× | 7.52–7.67 |
| Divided by 371 | 74.72 | 76.77 | 0.97× | 0.81–0.998 |
| Alternating all three | 79.31 | 34.34 | 2.31× | 1.75–2.75 |

The difficult fraction case regressed by 2.7%. Checking fast-path
eligibility adds work before a full libc conversion. An experimental
binary64 mask to reject nonmultiples early gave 1.020× against the
candidate, interval 0.948–1.122 on this case. The additional representation
assumptions did not justify keeping it. The float profiles put 831 of
889 difficult-case samples and 296 of 357 mixed samples in shared or
unsymbolized code. Whole and dyadic inputs put 45/79 and 35/96 samples
respectively in the formatting helper. A correctly rounded replacement
for the full libc path remains open.

## Reproduction and checks

Use the preserved dev.4 snapshot, the release driver, Linux, Clang and
LLVM opt. The numeric oracle matched 44,008 integer format/capacity
cases, 67,202 f32/f64 format cases and 40,154 valid or malformed parser
inputs. Optimized IR differential execution matched 871 generated
integer rows and the exact panic for failed growth with observable
capacity. The candidate ran with ASan, UBSan and leak detection.
The separate integration test covers interpreter, debug and release
execution, IR structure, custom display, observable capacities, escaped
strings, signed extrema, both floating-point widths and evaluation order.

```sh
p=benchmarks/v09/dev5
d=target/dev5/format-recheck
mkdir -p "$d"
python3 "$p/format_oracle.py"
python3 "$p/format_differential.py"
cargo test -p tep --locked --test format_storage
clang -O3 -ffp-contract=off -pthread "$p/format_bench.c" target/dev5/base/runtime/host.c -lm -o "$d/old"
clang -O3 -ffp-contract=off -pthread "$p/format_bench.c" runtime/host.c -lm -o "$d/new"
for k in 0 1 2 3; do
    taskset -c 2 python3 "$HOME/.codex/skills/optimize/scripts/bench_compare.py" \
        --baseline "$d/old $k 250000" --candidate "$d/new $k 250000" \
        --check-output --warmup 2 --runs 9 --json
done
```

In the [archive](../../benchmarks/v09/results/linux-x64-dev5/format-pilots.json.gz),
`meta` lists the counter order, seeds and executable hashes. Keys
ending in 26 or 28 correspond to the interpolation or float-parse
kernel. These use the shared harness with two warmups and checksum
validation. The prebuilt dev.4 portable group came from
`target/dev4/main/portable-library/tep`. Intermediate links use the
same Clang flags and the locally built driver with release IR.
`case0` through `case3` hold the helper's summaries in table order,
`alt0` through `alt3` compare the rejected mask to the retained code,
and `profile-*` records the separate Linux SIGPROF samples.
