# Abstraction costs on Linux x86-64

Run `python3 benchmarks/abstractions/run.py`. The script rebuilds tep and
overwrites the local results file. The [recorded run](linux-x86_64.json)
includes raw observations, compiler and system versions, source and binary
hashes, commands and the dispersion of each measurement. The generated
assembly is in `target/abstractions/kernels.s`.

The host reported an Intel Core i5-13420H, Linux x86-64, glibc 2.44, Clang
23.1.7, Rust 1.100.1, GNU ld 2.47 and tep 0.1.0-dev. The native tep and C
kernels used Clang at -O3. Rust used -O. No per-machine CPU tuning or core
pinning was requested.

Each row summarizes 20 fresh processes. Order is shuffled within each round
using seed 24. Each process warms up once, then times one call with 200,000
items using CLOCK_MONOTONIC. Startup and output are outside the timer.
Python independently recomputes the expected 64-bit recurrence and reduction.
The C harness counts calls to malloc and realloc via linker wrappers. This
counts attempts, including growth, without counting allocator-internal work.

| Kernel | Median ns/item | MAD | Median interval | Allocation calls per run |
| --- | ---: | ---: | ---: | ---: |
| direct | 0.418 | 0.083 | 0.358–0.502 | 0 |
| generic | 0.443 | 0.117 | 0.418–0.579 | 0 |
| dynamic | 3.228 | 0.619 | 2.878–4.175 | 0 |
| indirect | 0.470 | 0.060 | 0.418–0.537 | 0 |
| table | 3.142 | 1.117 | 2.540–4.458 | 0 |
| empty | 0.485 | 0.142 | 0.418–0.627 | 0 |
| capture | 0.433 | 0.117 | 0.386–0.563 | 0 |
| option | 0.407 | 0.076 | 0.334–0.502 | 0 |
| result | 0.407 | 0.087 | 0.327–0.470 | 0 |
| box | 11.470 | 2.594 | 10.056–14.125 | 200000 |
| hand | 12.359 | 2.170 | 11.325–14.502 | 1 |
| grow | 12.411 | 2.058 | 10.136–14.282 | 19 |
| chain | 11.530 | 2.376 | 9.351–14.624 | 1 |
| rust | 0.443 | 0.112 | 0.334–0.496 | 0 |
| c | 0.407 | 0.094 | 0.313–0.443 | 0 |

MAD is the median absolute deviation in ns/item. The interval uses the sixth
and fifteenth ordered observations. Shared-host noise and frequency changes
can be large compared with these short timings.

## Interpretation

The scalar controls in [C](harness.c) and [Rust](control.rs) compute the same
wrapping recurrence as the [tep variants](kernels.tep). Generic passes a
concrete trait implementation. Empty and capture use a noncapturing function
and a closure borrowing one scalar. Option and Result take the success branch.
The optimized direct loop groups eight recurrence steps. This makes its
time per item unsuitable as an estimate of the latency of a single call.

The branch-selected function pointer in `bench_indirect` became specialized
loops. The indexed callback in `bench_table` retained a register-indirect
call, as did the trait object in `bench_dynamic`. These kernels include the
effects of missed inlining. Box allocates and frees an owner on every step.

Hand, grow and chain include vector construction, filling, reduction and
destruction. Hand and chain reserve the full length. Chain filters even
values, maps to residues modulo 1000 and sums. Both used one allocation,
while growth from zero took 19 allocation calls. The handwritten times vary
substantially. These results give no stable ordering of the reduction loops.
Only the scalar recurrence has matched C and Rust controls in this experiment.
