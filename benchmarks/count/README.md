# Counting a byte on x86-64 Linux

Run `python3 benchmarks/count/run.py` from the repository root. It builds the
release compiler, invokes the three toolchains, links a common C driver and
saves individual observations and summary statistics in `target/count/results.json`.
The [recorded run](linux-x86_64.json) predates the interpreter expansion. It
includes commands, tool versions, host
details and content hashes of the benchmark inputs and compiler.

## What is measured

The [tep routine](../../tests/ffi/count.tep), [C routine](count.c) and
[Rust routine](count.rs) export the same C interface. The [driver](harness.c)
checks status codes for null pointers, empty and oversized extents, verifies
every measured total and consumes the output. Each process fills its input
with the high bytes of a deterministic 32-bit recurrence seeded with 37.
Three warm-up calls precede timing. The driver repeats the same input to scan
8 MiB per sample. A 32-byte input thus includes 262,144 calls across the ABI.
Setup, checks of final totals and output are outside the timed region.

The script interleaves languages in a seeded random order over 20 rounds.
Each round uses a new directory, repeats the object build unchanged, links
and launches the common executable. A launch with no arguments returns
immediately. The launch measurement includes process creation and waiting.
Rust incremental mode and tep artifact reuse are enabled. Clang recompiles
the C object. File and OS caches are left warm. Edits to source are outside
this timing experiment.

The C count is unsigned with the input length already bounded by the
signed pointer maximum. tep checks arithmetic. Rust uses explicit checked
addition and aborts on overflow. All three use a generic x86-64 instruction
set, separate compilation and the same linker. The C harness uses Linux
procfs for process peak RSS. GNU ld wrappers count direct malloc, calloc
and realloc calls made by linked objects during the measured loop. These
counters exclude private calls within shared libraries and startup.

## Recorded results · 2026-12-23 UTC

Medians from one Intel Core i5-13420H host running Linux. Clang 23.1.7,
rustc 1.100.1 and tep 0.1.0-dev were used. The data describes this workload
and machine only.

| Measurement | tep | C | Rust |
| --- | ---: | ---: | ---: |
| Scan 8 MiB in 32-byte batches, ms | 5.738 | 5.504 | 5.273 |
| Scan 8 MiB in 32 KiB batches, ms | 5.718 | 5.200 | 5.877 |
| Scan one 8 MiB input, ms | 2.530 | 2.849 | 2.519 |
| Median absolute deviation for one 8 MiB input, ms | 0.026 | 0.014 | 0.013 |
| Median interval for one 8 MiB input, ms | 2.508–2.599 | 2.839–2.892 | 2.511–2.549 |
| Peak process RSS with 8 MiB input, KiB | 10,044 | 10,044 | 10,044 |
| Observed direct allocations per scan | 0 | 0 | 0 |
| Clean object build, ms | 48.27 | 25.18 | 44.16 |
| Unchanged object rebuild, ms | 18.50 | 23.39 | 32.43 |
| Compile driver and link, ms | 69.11 | 62.60 | 68.75 |
| Launch and exit, ms | 0.931 | 0.909 | 0.963 |
| Executable including common harness, bytes | 16,800 | 16,768 | 16,888 |

Intervals use the sixth and fifteenth ordered samples, approximately 95.9%
coverage for an independent continuous population median. Shared system load
and scheduler effects may correlate observations. The tep and Rust intervals
overlap for the large input. The difference between short and long scans
warrants checking generated loop code and call overhead before drawing a
performance conclusion. Clean compilation also took longer for tep than C.
No comparisons to a previous tep release are available.
