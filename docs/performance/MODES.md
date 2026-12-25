# Native build modes in 0.9.0-dev.3

[CLI](../tools/cli.md) · [Compiler study](DEV2.md) · [Latency runner](../../benchmarks/v09/dev3/latency.py)

## Choosing a release mode

The portable default stays at O3. The dev and test profiles stay at O0, and
size stays at Oz. The compiler still emits checked arithmetic, panic paths,
ordinary floating-point operations and debug metadata in the usual places.
The new switches apply to native code generation. Use `--release --emit ir`
to inspect release lowering. Host objects additionally carry DWARF.

| Build option | Effect and limits |
|---|---|
| `--release --opt-level 2` | Select O2 for the generated module. Use 3 for the normal release policy. |
| `--release --target-cpu native` | Ask Clang for `-march=native` on an x86-64 host build. The executable requires that CPU's instruction set. This tunes code generation and leaves source `target_feature` conditions at the baseline. |
| `--release --target-cpu x86-64-v3` | Select an explicit deployment minimum. This also supplies the corresponding feature guarantees during checking. Existing [target tiers](../systems/hardware.md) still work. |
| `--release --lto thin` or `--lto full` | Build the program and the hosted runtime as LLVM bitcode. Link them with LLD and the chosen O2 or O3 level. |
| `--release --pgo-generate` | Instrument the generated module with LLVM IR counters. Choose a profile output with `LLVM_PROFILE_FILE` when running it. |
| `--release --pgo-use FILE` | Apply a merged LLVM profile. Use the same program, compiler version, optimization level, target CPU and LTO mode used in training. |

LTO and PGO currently require a Linux host executable and the default host
driver and sysroot. They do not apply to object, archive or shared-library
outputs. Select a build that emits only the executable. LTO needs a matching
`ld.lld` and the local C development headers.
PGO needs the Clang profiling runtime and `llvm-profdata`. Use an explicit
CPU tier with LTO. In the local Clang driver trace the link plugin received
only the native model name, losing the list of disabled host features.
The compiler rejects that combination. It never enables CPU dispatch, fast
math, identical code folding or post-link rewriting by default. Function and
data sections and ELF garbage collection remain enabled. Folding functions
would require a separate audit of address identity. No BOLT executable was
available on this host. Automatic CPU dispatch would require multiple code
variants, checks for usable CPU features and a stable baseline fallback.
This release leaves that choice explicit. The extra build work and the
variation in runtime across workloads make LTO and PGO opt-in.

### Training and evaluation

Run these commands from the source tree after building the release driver.
This calculator example uses separate expressions to exercise the training
and evaluation paths. It demonstrates the mechanism, and its output does
not establish a speedup.

```bash
tep=target/release/tep
src=examples/apps/calc/src/main.tep
out=$(mktemp -d)
"$tep" build "$src" --release --pgo-generate -o "$out/train"
printf '1+2*3\nquit\n' | LLVM_PROFILE_FILE="$out/train.profraw" "$out/train"
llvm-profdata merge "$out/train.profraw" -o "$out/calc.profdata"
"$tep" build "$src" --release --pgo-use "$out/calc.profdata" -o "$out/eval"
printf '((3-1)*12)/6\nquit\n' | "$out/eval"
```

The first version of the experiment revealed that LLVM prefixes internal
function names with the temporary IR path. An instrumented binary produced
valid counters that the next compilation silently failed to match. The
profiled module now uses a stable LLVM `source_filename`. Source debug
metadata retains the user's file and spans. Missing profile data diagnostics
and control-flow mismatches become errors on the tested LLVM toolchain.
Profiles with the same function names and control-flow hashes can still
describe unrelated data. Keep the training artifacts for each executable
separate.

The normal host release uses the embedded runtime object. Whole-program
LTO rebuilds the runtime privately at O2 and avoids allocator builtins,
strict C alias assumptions and floating-point contraction in that module.
This permits optimization across the runtime boundary at extra build cost.
Release mode selection enters the driver identity. Native, PGO and LTO
builds bypass both levels of artifact reuse because host features, changed
profile bytes, LLD and transitive runtime headers lie outside the existing
installation fingerprint. Output ownership and atomic publication checks
still apply. Portable O2 and O3 receipts remain distinct.

### Correctness checks

The calculator example returned 7 during training and 4 on its held-out
expression. It also passed with ThinLTO and full LTO combined with PGO,
including `llvm-dwarfdump --verify` on each final executable.

The [mode checks](../../benchmarks/v09/dev3/check_modes.sh) build six
release fixtures each at O2, O3, native, ThinLTO and full LTO. They compare
checked arithmetic, destructor order, unaligned storage, overlapping memory
moves and a threaded handoff against dev.2. Two test-only link wrappers
force allocation failure during vector growth or hash-table rehash. They
check the returned item, exactly-once drop and retention of the original
map. All 30 executions passed on the development driver. These checks use
no performance timings. The [integration tests](../../tools/tep/tests/optimization.rs)
also cover unsupported options, reuse across mode changes, profile replacement,
malformed link plans and byte-for-byte equality with Clang's normal link.

## Development linker

The [dev.2 trace](DEV2.md#final-trace-and-limits) measured 12.34 ms in
Clang and 24.95 ms in linking on a 44.77 ms fresh build. The first goal was
to remove redundant driver startup while retaining the selected platform
linker, startup objects, directory ordering and debugging behavior.

In a [20-round pilot](../../benchmarks/v09/results/linux-x64-dev3/driver-pilot.json.gz)
on CPU 4, a fresh dev.2 hello took 47.92 ms. Linking fixed objects with the
Clang driver cost 25.04 ms. Calling its exact GNU ld command cost 14.62 ms
and produced byte-identical executables. The resulting
10.42 ms opportunity predicted about 37.5 ms end to end. The two remaining
external steps alone were expected to cost about 27 ms, leaving around
3 ms for everything else under the 30 ms edit target.

The pilot used an O0 object compiled from dev.2's `--emit ir` output for
`examples/hello.tep` and the host runtime. The fixed object omitted DWARF.
All complete development builds retained it. The archive includes both
linker argument lists. For
a different installation obtain the direct command locally with the same
Clang invocation and `-###`. Two warmups preceded the pilot. Each round
shuffled the three commands with seed 90317, removed the product and its
receipt before each build and executed the program after stopping the timer.

The native Linux x86-64 source build asks the system Clang driver for the
development link arguments in an empty environment with a system-only
PATH. It accepts a single invocation of `/usr/bin/ld`, known options,
tracked startup objects and system search directories. It snapshots those
directories with the other package-managed inputs and hashes the link plan
into the build ID. At a qualifying development build, the compiler passes
the original ordered arguments directly to ld, replacing only the generated
object, runtime object and output paths. It invokes no shell.

The fast path is limited to a reusable, hosted development executable with
the exact matching [installation snapshot](../../benchmarks/v09/dev2/backend.md#cache-safety-and-portability).
Changed or unsupported installations, unknown options, user Clang settings,
SDKs, external libraries, board descriptions, custom drivers and cross builds
use ordinary driver discovery. The optimization leaves the LLVM pruning
proof, code generation, debug information and output receipt checks intact.
A profile-enabled build records `link_plan_hits`. If ld fails, the
driver reports its stderr with the host-plan context and discards the staged
product. Explicitly setting
`TEP_CLANG=/usr/bin/clang` selects the ordinary path for comparison.

Changing the default driver to GCC or using LLD for development could change
the runtime search policy or the linked image layout. The selected approach
retains the existing linker's decisions. Reusing a function object after a
private edit would also require splitting the single LLVM module and tracking
specialization, symbols, source locations and debug ranges. The measured
build still regenerates that module and links it when its output changes.

## Timed builds and compiler latency

### Distribution compiler

The [distribution repeat](../../benchmarks/v09/results/linux-x64-dev3/latency-driver.json.gz)
rebuilds the phase probe from the same sources as the shipped driver
(`83adde7a…`). It uses the same CPU, ordering seed and 60-round protocol
as the earlier measurements. Times are in milliseconds. A ratio above
one favors dev.3.

| Task | Budget ms | dev.2 ms | dev.3 ms | dev.3 p95 | dev.3 p99 | Ratio [interval] |
|---|---:|---:|---:|---:|---:|---:|
| Semantic check, 1,024 records | 10 | 7.025 | 7.083 | 7.350 | 7.484 | 0.992× [0.971, 1.015] |
| Ownership recheck, 1,024 records | 2 | 0.589 | 0.595 | 0.624 | 0.636 | 0.989× [0.964, 1.013] |
| Standalone hello, fresh | 40 | 45.105 | 35.361 | 37.328 | 37.829 | 1.276× [1.253, 1.304] |
| Hello project, fresh | — | 45.024 | 35.438 | 37.649 | 40.066 | 1.270× [1.237, 1.290] |
| Hello project, unchanged | 5 | 2.570 | 2.678 | 2.856 | 2.887 | 0.960× [0.937, 0.993] |
| Private arithmetic edit | 30 | 46.044 | 36.525 | 38.176 | 42.233 | 1.261× [1.236, 1.282] |
| LSP diagnostic | 10 | 1.958 | 1.969 | 2.170 | 2.267 | 0.995× [0.963, 1.038] |
| REPL expression | 5 | 0.917 | 0.906 | 1.046 | 1.100 | 1.011× [0.954, 1.073] |

The private edit is the only missed budget. The first build of that project
took 45.792 and 36.466 ms. Median peak RSS for the edited build was
76,976 KiB in both cases. The executable stayed at 21,616 bytes. The
standalone build stayed at 21,216 bytes with 74,636 and 74,644 KiB peak.
The independent optimize helper including setup and execution measured
1.252× [1.241, 1.267] speedup with identical output.

The first unchanged invocation after a build slowed 4.2%. Median CPU
time rose from 2.489 to 2.599 ms. Median peak RSS fell from 8,832 to
8,312 KiB. The semantic, ownership, LSP and REPL intervals include parity.

Two independent 120-round runs separate effects that are easy to
confound with fresh compilation or a preceding semantic check.

- [Repeated receipt hits](../../benchmarks/v09/results/linux-x64-dev3/receipt-driver.json.gz)
  took 2.794 ms [2.721, 2.899] and 2.920 ms [2.883, 3.074].
  Their 99% intervals overlap. Five traces per build showed one extra
  metadata query (186 → 187), 74 reads and no writes or child builds.
  Median minor faults rose from 355 to 378. Instructions rose from
  10.291 to 10.339 million. The compiler text section grew from
  11,817,456 to 11,933,920 bytes. These observations leave the exact
  cause of the first-hit delay open.
- [Ownership in isolation](../../benchmarks/v09/results/linux-x64-dev3/ownership-driver.json.gz)
  took 0.594 ms [0.589, 0.600] and 0.598 ms [0.592, 0.601]. Seven
  pairs of hardware samples put cycles at 2.155 and 2.161 million
  for 8.854 million instructions each. The earlier 4.7% ownership
  regression did not reproduce with the newly linked probe.

### Earlier measurements

The [IR study measurements](../../benchmarks/v09/results/linux-x64-dev3/latency.json.gz)
compare the frozen dev.2 compiler with the dev.3 executable used for the main sweep
(`00aa7219…`) on CPU 4 over 60 shuffled rounds after two warmups. The
published medians come from the [earlier study](DEV2.md#original-baselines-and-repeated-measurements).
Times are in milliseconds. The last column divides the new dev.2 median
by the dev.3 median, so a value above one favors dev.3.

| Task | Budget ms | Published dev.2 | dev.2 ms | dev.3 ms | dev.3 p95 | dev.3 p99 | Ratio [interval] |
|---|---:|---:|---:|---:|---:|---:|---:|
| Semantic check, 1,024 records | 10 | 6.18 | 7.018 | 7.040 | 7.328 | 7.459 | 0.997× [0.978, 1.017] |
| Ownership recheck, 1,024 records | 2 | 0.58 | 0.590 | 0.615 | 0.634 | 0.648 | 0.959× [0.932, 0.990] |
| Standalone hello, fresh | 40 | 45.88 | 45.004 | 35.009 | 36.512 | 39.606 | 1.285× [1.258, 1.313] |
| Hello project, fresh | — | — | 44.970 | 35.003 | 36.215 | 42.681 | 1.285× [1.263, 1.306] |
| Hello project, unchanged | 5 | 2.79 | 2.589 | 2.543 | 2.696 | 3.141 | 1.018× [0.985, 1.044] |
| Private arithmetic edit | 30 | 48.01 | 46.090 | 35.964 | 37.299 | 41.631 | 1.282× [1.260, 1.309] |
| LSP diagnostic | 10 | 2.02 | 1.990 | 1.949 | 2.156 | 2.419 | 1.021× [0.981, 1.057] |
| REPL expression | 5 | 0.90 | 0.922 | 0.901 | 1.025 | 1.220 | 1.023× [0.970, 1.091] |

Six of seven median budgets passed. The private edit still missed its
budget by 5.96 ms. The first build of that same project took 45.67 and
35.76 ms respectively. The fresh and edited builds saved about 10 ms,
consistent with the pilot. The unchanged build showed no clear difference
in this comparison. Its median peak RSS rose from 8,848 to 9,980 KiB.
For a standalone fresh build the medians were 74,646 and 74,630 KiB,
and both executables occupied 21,216 bytes. The edited project stayed at
21,616 bytes with median peaks of 76,964 and 76,972 KiB.

The separate 60-run build-and-run comparison took 47.35 and 37.46 ms
including shell setup and execution. The optimize helper reported a 1.264×
speedup with a 95% interval of 1.251–1.277× and identical output on all runs.

### Ownership recheck

The IR study ownership median rose by 25 µs, or 4.3%. The compiler's semantic
checker and frontend sources are identical to those of dev.2. In both phase
probes, `nm -S -C` and `objdump -d` show that `borrowck::verify_inner`
occupies 42,478 bytes and has the same sequence of 8,211 instruction
mnemonics. It moved from 0x33e220 to 0x3402d0. Both probes also link
the LLVM emitter.

An [independent run](../../benchmarks/v09/results/linux-x64-dev3/ownership-confirm.json.gz)
omitted the preceding timed semantic check. The same probes verified the
typed body in 60 more shuffled rounds. Median ownership rose from 0.580 ms
(99% interval 0.573–0.589) to 0.607 ms (0.600–0.616), a 4.7% slowdown.

Seven additional pairs of user-mode counter samples per probe estimate
the cost per call. Each pair subtracts a setup-only process from a process
running 32 batches, then divides by the actual count of checks including
warmups (157–160). Timing and printing overhead remain in these estimates.

| Median per ownership check | dev.2 | dev.3 |
|---|---:|---:|
| Instructions | 8,854,334 | 8,854,319 |
| Cycles | 2,166,489 | 2,276,325 |
| Instructions per cycle, ratio of medians | 4.09 | 3.89 |
| Cache misses | 1,167 | 1,313 |
| Branch misses | 297 | 303 |

The regression repeats in this linked phase probe. Similar instruction
counts with higher cycle counts are consistent with code layout sensitivity.
The cache events vary widely (456–3,131 per call on dev.3), so the data
cannot identify a specific cause. The complete semantic check showed no
clear slowdown. The 2 ms ownership budget still has 1.38 ms to spare.

### Unchanged builds in the first candidate

The [first candidate](../../benchmarks/v09/results/linux-x64-dev3/latency-first.json.gz)
was measured before the later emitter revisions, with 60 paired rounds
and two warmups. It reduced the fresh hello project from 44.74 to 35.27 ms
and the private edit from 45.67 to 36.36 ms. The unchanged project rose
from 2.56 to 2.76 ms. The two 99% sign intervals for that row were disjoint
at 2.54–2.59 and 2.71–2.80 ms. Median CPU time also rose, from 2.49 to
2.67 ms. That comparison measures the first invocation immediately after
a different fresh-build path in each compiler. The installation manifests
differed by a single additional library search directory. The receipt-only
experiment below checks how much of this effect survives repeated hits.

The [receipt-only rerun](../../benchmarks/v09/results/linux-x64-dev3/receipt.json.gz)
used the same first candidate. It prebuilt both projects and verified a
`Fresh` response before 60 shuffled rounds of unchanged builds. The
medians were 2.50 and 2.64 ms. The 99% intervals overlapped at 2.36–2.59
and 2.55–2.77 ms. Separate untimed probes took five hardware samples and
five syscall traces per compiler. Median observations were as follows.

| Repeated receipt hit | dev.2 | First dev.3 |
|---|---:|---:|
| User-mode instructions | 10,291,220 | 10,338,955 |
| User-mode cycles | 5,200,375 | 5,232,624 |
| Minor faults | 355 | 390 |
| Metadata queries | 186 | 187 |
| Reads / writes | 74 / 0 | 74 / 0 |
| Executions | 1 | 1 |

No child compiler or linker ran. The extra metadata query is consistent
with the extra library directory. The larger count of minor faults and
the increased driver text size (11,817,456 to 11,910,560 bytes per GNU
`size`) suggest a startup or page layout effect. The probes cannot
attribute the full delay to either cause.

## Reproducing the development results

Start with the [isolated compilers](../../benchmarks/v09/dev3/README.md#rebuild-isolated-controls)
and a clean output path. The probe builder copies the root lockfile into its
destination. The paths below keep the baseline and candidate separate.
The optional `--helper` argument points to the optimize skill's local
`scripts/bench_compare.py`. Omit it to run only the seven target probes.

```bash
python3 benchmarks/v09/harness/phases.py target/dev3/dev2 target/dev3/local-probes/dev2
python3 benchmarks/v09/dev3/latency.py --cpu 4 --trials 60 \
  --baseline-probe target/dev3/local-probes/dev2/target/release/probe \
  --rebuild-probe target/dev3/local-probes/dev3 \
  --helper "$HOME/.codex/skills/optimize/scripts/bench_compare.py" \
  --out target/dev3/local-latency.json.gz
python3 benchmarks/v09/dev3/ownership_probe.py --cpu 4 --trials 120 \
  --baseline-probe target/dev3/local-probes/dev2/target/release/probe \
  --candidate-probe target/dev3/local-probes/dev3/target/release/probe \
  --out target/dev3/local-ownership.json.gz
python3 benchmarks/v09/dev3/receipt.py --cpu 4 --trials 120 \
  --out target/dev3/local-receipt.json.gz
flock target/v09/.timing bash benchmarks/v09/dev3/check_modes.sh
cargo test --locked -p tep --test optimization
```

The Linux runner pins both drivers and their child processes to one CPU.
Every round shuffles compiler order with seed 90317. The runner discards
the first two rounds. Each subsequent round starts a new phase probe,
LSP and REPL process, a clean hello project and a clean arithmetic project.
The phase API test excludes parsing and AST restoration. It checks 1,024
records and separately rechecks ownership of the typed body. The final phase
probe was rebuilt from the same source as the final driver. The session
helpers verify the diagnostic, source position, repair and exact REPL
response. Each hello build has an unchanged follow-up, and the arithmetic
build is followed by a private function edit. A separate standalone hello
build matches the published 45.88 ms direct file measurement. Use
`--project-only` to repeat the first candidate's block without the direct
file row. The runner checks every executable's stdout outside the measured
interval. The optional helper separately includes shell startup, a fresh
output directory and execution in each time sample. The recorded Linux
wait4 peaks represent the largest individual process in each tree.

The sign intervals use the [dev.2 calculation](DEV2.md#method-and-provenance).
Ratios divide opposite endpoints of 99% marginal intervals. They provide
at least 98% per-comparison coverage under independent trials, with no
multiple-workload correction. Pinning cannot remove frequency changes,
desktop activity or thermal effects.
