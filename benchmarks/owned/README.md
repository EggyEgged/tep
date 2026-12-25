# Consuming a vector of owned records

On Linux run `python3 benchmarks/owned/run.py` from the repository root.
Set `TEP_BASELINE` to an absolute path to a previously built tep executable
to include the comparison. The script writes assembly and a new results file
under `target/owned`. The [recorded samples](linux-x86_64.json) came from
the 0.3 cursor change and the original 0.1.0-dev compiler at 63ea455.
Both objects link with the same hosted runtime and C harness.

Each timed call reserves and fills a vector, consumes either one or all
of its non-Copy records, sums their indices and destroys remaining storage.
The harness checks the sum and exactly one wrapped malloc/realloc call.
It warms up once in each fresh process. The driver shuffles all conditions
in each of 20 rounds with a fixed seed. Timings use CLOCK_MONOTONIC.
These include construction and cleanup, and exclude process startup.

| Records | Consumed | Previous median ± MAD (µs) | Cursor median ± MAD (µs) |
| ---: | ---: | ---: | ---: |
| 8,192 | 1 | 65.344 ± 3.053 | 43.522 ± 19.502 |
| 16,384 | 1 | 184.731 ± 6.703 | 127.105 ± 50.203 |
| 32,768 | 1 | 357.502 ± 15.412 | 322.926 ± 69.012 |
| 8,192 | all | 2,973.556 ± 65.800 | 51.574 ± 22.690 |
| 16,384 | all | 15,679.620 ± 325.558 | 194.382 ± 19.968 |
| 32,768 | all | 66,713.815 ± 467.622 | 346.080 ± 51.107 |

The old full traversal called `tep_rt_remove` for every element. The new
assembly has no such call. Each step advances an index with no suffix
copy, so consuming and cleaning up n records takes O(n) element operations.
Early exit still pays construction cost. High relative dispersion at short
durations limits conclusions about small inputs and early exit. This
experiment measures one x86-64 machine and makes no cross-language claim.

## 0.3.0-dev.2 rerun (against 0.3.0-dev.1 baseline)

The committed [linux-x86_64.json](linux-x86_64.json) remains the historical
baseline. Re-running `python3 benchmarks/owned/run.py` on 0.3.0-dev.2
(`target/owned/results.json`, 20 rounds, 1 allocation call in every row):

| Records | Consumed | 0.3.0-dev.1 median ± MAD (µs) | 0.3.0-dev.2 median ± MAD (µs) |
| ---: | ---: | ---: | ---: |
| 8,192 | 1 | 43.52 ± 19.50 | 54.47 ± 18.83 |
| 16,384 | 1 | 127.10 ± 50.20 | 118.96 ± 38.87 |
| 32,768 | 1 | 322.93 ± 69.01 | 336.85 ± 83.28 |
| 8,192 | all | 51.57 ± 22.69 | 71.56 ± 10.95 |
| 16,384 | all | 194.38 ± 19.97 | 116.15 ± 31.04 |
| 32,768 | all | 346.08 ± 51.11 | 252.79 ± 82.42 |

All rows still make exactly 1 wrapped allocator call; high dispersion at
short durations limits small-size comparisons. See
[v03_compare](../v03_compare/README.md) for matched C and Rust controls.
