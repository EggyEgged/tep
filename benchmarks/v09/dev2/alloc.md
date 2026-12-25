# Allocation traffic and lexer storage

[CSV](../results/linux-x64-dev2/alloc.csv) · [Raw observations](../results/linux-x64-dev2/alloc.json.gz)

The [final library repeat](../results/linux-x64-dev2/alloc-final.csv)
([raw samples](../results/linux-x64-dev2/alloc-final.json.gz)) reproduced all
nine check allocation counts and byte totals. Median lex times in the
isolated frontend were 0.377 µs, 550.685 µs and 5,683.390 µs respectively.
The measurements below predate the final layout eligibility guard and
development-only backend change. Neither changed frontend code.

## Measurements

Linux x86-64, Core i5-13420H, glibc 2.44, rustc 1.100.1.

| Input | Driver | Check requests | Check MiB | Lex requests | Lex MiB | Requests/token | Requested B/token | Capacity B/token |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| hello | 0.8.0-dev.1 | 680,248 | 178.18 | 19 | 0.0024 | 1.357 | 176.1 | 94.9 |
| hello | 0.9.0-dev.1 | 523,232 | 127.51 | 19 | 0.0024 | 1.357 | 176.1 | 94.9 |
| hello | 0.9.0-dev.2 | 22,356 | 3.04 | 18 | 0.0023 | 1.286 | 170.4 | 106.4 |
| wide1024 | 0.8.0-dev.1 | 884,339 | 216.16 | 16,427 | 5.0465 | 1.001 | 322.4 | 162.7 |
| wide1024 | 0.9.0-dev.1 | 727,323 | 165.48 | 16,427 | 5.0465 | 1.001 | 322.4 | 162.7 |
| wide1024 | 0.9.0-dev.2 | 101,419 | 18.04 | 16,415 | 3.6110 | 1.000 | 230.7 | 154.8 |
| scale10000 | 0.8.0-dev.1 | 2,324,996 | 654.46 | 121,157 | 20.1920 | 0.999 | 174.7 | 88.2 |
| scale10000 | 0.9.0-dev.1 | 1,856,944 | 482.53 | 121,157 | 20.1920 | 0.999 | 174.7 | 88.2 |
| scale10000 | 0.9.0-dev.2 | 528,980 | 157.21 | 121,145 | 18.9423 | 0.999 | 163.9 | 88.2 |

| Input | Driver | Bytes | Tokens | Time in µs, median [99% interval] | MB/s | M tokens/s |
|---|---|---:|---:|---:|---:|---:|
| hello | 0.8.0-dev.1 | 38 | 14 | 0.744 [0.739, 0.754] | 51.05 | 18.81 |
| hello | 0.9.0-dev.1 | 38 | 14 | 0.735 [0.730, 0.750] | 51.70 | 19.05 |
| hello | 0.9.0-dev.2 | 38 | 14 | 0.374 [0.372, 0.379] | 101.51 | 37.40 |
| wide1024 | 0.8.0-dev.1 | 62,290 | 16,415 | 1,049.076 [1,040.326, 1,064.835] | 59.38 | 15.65 |
| wide1024 | 0.9.0-dev.1 | 62,290 | 16,415 | 1,089.884 [1,081.467, 1,109.487] | 57.15 | 15.06 |
| wide1024 | 0.9.0-dev.2 | 62,290 | 16,415 | 554.953 [549.696, 561.306] | 112.24 | 29.58 |
| scale10000 | 0.8.0-dev.1 | 322,403 | 121,221 | 9,319.007 [9,215.443, 9,495.817] | 34.60 | 13.01 |
| scale10000 | 0.9.0-dev.1 | 322,403 | 121,221 | 9,172.304 [9,036.816, 9,418.251] | 35.15 | 13.22 |
| scale10000 | 0.9.0-dev.2 | 322,403 | 121,221 | 5,712.339 [5,619.066, 5,925.350] | 56.44 | 21.22 |

From 0.9.0-dev.1 to 0.9.0-dev.2, requested bytes over a complete check
fell **97.6% for hello, 89.1% for wide1024 and 67.4% for scale10000**.
The isolated lexer ran 1.96×, 1.96× and 1.61× faster on those inputs.
Dividing the conservative interval endpoints gives respective ranges of
1.93–2.02×, 1.93–2.02× and 1.53–1.68×. These are comparisons of complete
frontend builds. They cannot assign these gains to an individual edit.

A token still occupies 80 bytes before its strings. Preallocation saves
12 growth requests on each large case. On hello, capacity grew from 16 to
18 slots, an extra 160 bytes of retained vector storage, even though total
requested bytes fell slightly. On the largest file the lexer still makes
roughly one request per token. At the [earlier streaming copy rate](../../../docs/performance/BASELINE.md)
of 29.55 GB/s, scanning 322,403 source bytes and writing 121,221 shallow
tokens alone would cost about 0.34 ms. This partial model leaves out
allocation, string data, dispatch and cache effects. The measured 5.71 ms
makes token-string ownership a useful next experiment.

## Method

The test inputs are the repository hello program, 1,024 independently read
records from [wide](../datasets/generate.py) and the 10,000 dependent updates
in [scale](competition_sources.py). Input generation happens before measurement.
All drivers must accept each input without diagnostics both with and without
the observer. Complete token debug streams must agree byte-for-byte across
versions, including raw and decoded strings, spans, layout tokens and EOF.

- **CLI checks** run `tep check` in a fresh process. The glibc observer counts
  successful malloc, calloc, realloc and posix_memalign calls, including process
  startup and teardown until the observer's destructor. Realloc contributes its
  full new requested size. The table reports medians of three process counts.
  A separate four-request self-test verifies a 357-byte total.
- **Lexing** uses an out-of-tree safe Rust probe linked against each release
  frontend. The allocation run compares processes with zero, one and two extra
  lexes of an already loaded source. The increments must agree exactly. Each
  additional token vector must equal the first. This removes setup, output
  and teardown unrelated to lexing.
- **Throughput** comes from a separate run without the allocator observer.
  Each fresh process warms the lexer once. It times at least two calls and
  at least 8 ms of lexing, excluding destruction of the result, input loading
  and checking the returned token count. Two warmup rounds precede 20 shuffled
  rounds per file, pinned to CPU 4 with seed 90317. Rates divide file bytes or
  token count by the median per-call time. MB and M mean powers of 1,000.
  The [dev.1 interval rule](../../../docs/performance/METHODOLOGY.md)
  supplies 99% marginal order-statistic intervals for each time median.

Requested bytes quantify allocation traffic. Retained token capacity sums the
token vector capacity times the shallow token size and the raw and decoded
string capacities. This excludes the source database, stack, allocator rounding
and fragmentation. Library-private allocator calls and memory mappings may bypass
the observer. Use the [process census](competition.md#independent-oracle-and-census)
for sampled compiler and toolchain RSS.

## Reproduce

On Linux/glibc, prepare the [reference tools](competition.md#prepare-independent-drivers)
and build a matching release frontend for each driver. The two historic defaults
use the original phase-probe release trees. The candidate defaults to
`target/release`. On a new checkout use separate Cargo release artifact
directories as follows. The options below name the frontend **directories**.
Driver locations are the ones in the reference instructions.

```bash
set -eo pipefail
flock target/dev2/hardware.lock cargo build --release --locked -p tep_frontend
for tree in v09 dev2; do
    (cd "target/$tree/reference" &&
        flock ../../dev2/hardware.lock cargo build --release --locked -p tep_frontend --target-dir ../baseline)
done
flock target/dev2/hardware.lock python3 benchmarks/v09/dev2/alloc.py \
    --tep08 target/v09/baseline/release --tep1 target/dev2/baseline/release \
    --cpu 4 --trials 20 --out target/dev2/alloc/replay
```

Use an available performance core. Supply a new output directory for each
run. Both the traditional Cargo `deps` tree and the per-unit output layout
are supported. The raw record identifies driver, frontend, probe and source
digests. Rebuilding from the same source in another directory may change
the artifact digests.
