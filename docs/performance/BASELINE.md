# Performance baseline · 0.9.0-dev.1

[Results](RESULTS.md) · [Method](METHODOLOGY.md) · [Reproduction](../../benchmarks/v09/README.md)

## Reference and machine

The working tree started clean at `783eb311e9629bcf88ccd798e3b5080610a0f8c3`.
Before touching performance-sensitive code, the 0.8.0-dev.1 debug and release
artifacts were preserved under `target/v09/baseline` and the Git archive was
extracted to `target/v09/reference`. The prior suites, numbers and distribution
archives stay in place. The reference release driver's SHA-256 was
`1238406ae31e138d22cb0ef7b7dbfd80155b084ec0572058b9126b0fda8139a4`.
Build directories are local. The source revision, commands, archived trials
and executable hashes are the portable record.

On 2026-12-25 UTC the host was a Linux x86-64 laptop with an Intel Core
i5-13420H, four performance cores with SMT, four efficiency cores and
12 MiB shared L3. The single-thread CPU was 4, with CPUs 0, 2 and 6 also
available for systems and application runs. They are four distinct physical
performance cores. The advertised upper frequency was 4.6 GHz. The governor
was powersave. Frequency, thermals, system services and the desktop remained
under OS control. Trials are local observations.

The available toolchains were Clang/LLVM 23.1.7, GCC 16.2.1, rustc 1.100.1,
GNU ld 2.47, glibc 2.44, Node 26.15.1 and Python 3.14. The raw metadata
includes version strings, CPU flags, affinity, commands, seeds, source and
compiler digests. Git HEAD still points to the starting revision during
development. Use the digests to identify the candidate. The initial portable
driver preceded an AArch64 bare-metal alignment correction. All three Linux
kernel modules emitted by the final compiler compared byte-for-byte equal
to those originally measured. The differing driver hashes remain in the data.

## Verified starting state

| Existing checks | Observed on 0.8 |
|---|---|
| Locked workspace, debug and release | 253 tests passed in each |
| Examples and runtime | 63 matched differential examples, 80 sanitizer checks |
| Concurrency | 32 programs including ThreadSanitizer, three link checks |
| Cross compilation | 17 targets verified IR and objects, browser ABI and SIMD, WASI, hosted x86-64 C interoperability |
| Systems | Two freestanding profiles, QEMU kernel checks, 14 board cases |
| Applications | 15 packages in each of development, release and sanitizer modes, 41 package tests each plus task API integration |
| Tooling | 11 templates, nine book programs, three extension tests, ecosystem and Node playground checks |

## Before any edit

The [preliminary archive](../../benchmarks/v09/results/progression.json.gz)
holds the original 20-trial CLI and library data, SIGPROF histograms, a
separate command comparison and subsequent interleaved experiments.
The wide fixture creates many distinct locals, each read once. It exposes
the cost of repeatedly visiting unrelated move paths. N counts records.

| N | 0.8 check median, ms | Ownership re-verification probe, ms |
|---:|---:|---:|
| 64 | 61.56 | 0.85 |
| 128 | 64.06 | 2.51 |
| 256 | 71.25 | 8.54 |
| 512 | 96.17 | 31.67 |
| 1024 | 189.84 | 119.02 |

The probe column was an early single invocation with an internal warmup and
batching. It identified scaling. Use the repeated toolchain rows for
comparisons. Of 1,864 sampled instruction pointers in the wide check,
586 landed in `Point::access` and 568 in `verify_inner`. These are
exclusive samples, including inlined code. In the library check 766 of
2,106 samples could not be assigned to a main-executable symbol.
The [library profile](../../benchmarks/v09/profiling/library.md) gives
the original eleven workload medians, allocation counts and hot functions.
Complete comparisons reran 0.8 interleaved with the candidate and competitors.

## Optimization ledger

Estimates in the second column are hypotheses for the local workload.
Measurements in each row use the same interleaved block. Except for compiler
checks in milliseconds, units are microseconds per complete call. Each
intermediate has 20 fresh-process samples. Timings across blocks can drift.
The final cross-language matrix is a separate experiment.

| Stage and intervention | Expected effect | Observed medians and trade-off |
|---|---|---|
| 1. Restrict missing-path operations to a local's sorted interval | Remove roughly 50–60% of wide check time | 190.16 → 75.42 ms for 1024 locals. The library check changed 177.53 → 172.18 ms. Keeps ordered witnesses and the same overlap rules. |
| 2. Reuse liveness for an unchanged exit, including spans | Further 5–15% reduction | Wide 75.42 → 63.20 ms, library 172.18 → 142.47 ms, hello 57.60 → 45.15 ms. Equality costs a map comparison, changed exits still transfer. |
| 3. Lower capacity-proven vector push locally | About 2× on repeated pushes | Growing 8192 elements 33.35 → 10.70 µs, reserved borrowed 32.91 → 10.41 µs. Still 14 and one direct allocations. More inline code may alter instruction layout. |
| 4. Reuse first vacant hash slot when growth is unnecessary | Roughly 15% less insertion work | Insert and lookup 24.29 → 13.99 → 11.09 µs for original, push and probe revisions. Set operations 22.87 → 12.38 → 9.81 µs. Growth still re-probes. |
| 5. Filter UTF-8 candidates by first byte and share split logic | About 2× on low match density | Search 15.02 → 5.18 µs, split 19.63 → 8.21 µs, replace 29.12 → 17.64 µs. Empty patterns retain scalar boundary behavior. |
| 6–7. Stream replacement using suffix search or a forward scan | Save 10–20% by removing a temporary vector | **Both rejected.** 17.70 → 19.63 and 20.22 µs despite 35 → 23 allocations. Kept the earlier implementation. A separate borrowing-invalid prototype was never timed. |
| 8. Extend checked spare-capacity lowering to borrowed string spans | Around 20% on string construction | Build 6.59 → 5.05 µs, replace 18.48 → 12.43 µs, typed JSON 28.57 → 26.00 µs. Retains the split vector and exact result capacity. |
| 9. Use local terminator space for short decimals | Around 10% on short floats | 256 parses 18.09 → 16.18 µs, 256 → 0 direct allocator calls. JSON 25.11 → 23.98 µs, 664 → 536 calls. Costs 64 bytes of local storage. |

The separate `bench_compare.py` command comparison for stage 1 reported
188.80 → 75.93 ms, 2.487× with a 95% interval of 2.471–2.505×. Both
commands completed with identical output. The seeded move oracle separately
checked successful MIR and rejected-program diagnostics, since equality of
empty success output is weak evidence.

### Reading the archive

- `initial/baseline` contains compiler and kernel trials. Other `initial/`
  entries are instruction sample counts. `logs/check1` is the command check.
- In `logs/ownership` the key `tep` names the **original** compiler, followed
  by `pass1` and `pass2`. In `logs/step3` through `logs/step9`, `kernels08`
  means 0.8 and the other suffixes correspond to this ledger. Stage 9
  relinked the runtime. The hosted compiler IR did not need to change.
- `logs/wide1`, `wide2`, `library1` and `kernelSTAGE-ID` histograms show
  where costs moved. After stage 1 the wide profile had 80 liveness-solver
  samples out of 1,454. After stage 2 it had 34 of 1,202. Growth changed
  from 234 of 588 in append to 4 of 392 in reserve. In replacement,
  196 of 487 samples after stage 5 remained in append. Stage 8 had eight
  of 448 in reserve and 159 in split. After stage 9, 496 of 632 float
  samples remained outside resolved executable symbols. The next decimal
  experiment needs library attribution.
- `copy_64MiB_ns` contains 20 single-thread 64 MiB copies after two warmups,
  each verified by comparison. Counting one read and one write gives a
  median-rate reference of 29.55 GB/s. This is a streaming observation,
  independent of the cache-resident microbenchmarks.
