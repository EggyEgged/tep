# Reproducing the dev.2 compiler study

[Interpretation](../../../docs/performance/DEV2.md) · [Offline dashboard](../reports/linux-x64-dev2/index.html) · [All measurements](../reports/linux-x64-dev2/REPORT.md) · [CSV](../results/linux-x64-dev2/measurements.csv) · [Raw samples](../results/linux-x64-dev2/raw.json.gz)

Run from the repository root. The [dev.1 lab](../README.md) lists the Linux
build prerequisites. Use a prepared offline Cargo cache for the three
workspace lockfiles and the JSON control. The compiler suite also needs
Make, GCC, Clang, opt, llvm-ar, binutils, the system C headers, GLib and
yyjson. The optional counter runs need Linux x86-64, glibc and permission
for the requested events. Missing counters remain unavailable.

## Prepare immutable inputs

The reference archives in the study were kept in ignored build directories.
On a fresh checkout, create them once. If either directory exists, inspect
the existing build and omit its extraction. Do not replace saved binaries.

```bash
set -eo pipefail
mkdir -p target/v09 target/dev2
mkdir target/v09/reference
git archive 783eb311e9629bcf88ccd798e3b5080610a0f8c3 | tar -x -C target/v09/reference
mkdir target/dev2/reference
git archive dc2dc0ab5a8f0ffa6a28225b235168853105e698 | tar -x -C target/dev2/reference
for tree in v09 dev2; do
    (cd "target/$tree/reference" && cargo build --locked --release -p tep --target-dir ../baseline)
done
cp target/dev2/baseline/release/tep target/dev2/tep1
cargo build --workspace --locked --release
target/v09/baseline/release/tep --version
target/dev2/tep1 --version
target/release/tep --version
sha256sum target/v09/baseline/release/tep target/dev2/tep1 target/release/tep
```

The standalone phase and semantic probes are the dev.1 harness compiled
against each library. The build copies that version's private inference
module for the microbenchmark. Only the current library requires bincode.

```bash
PYTHONPATH=benchmarks/v09/harness python3 - <<'PY'
from pathlib import Path
from phases import build_probe
from shutil import copyfile
for root, folder in [('target/v09/reference', 'target/v09/probes/tep08'),
                     ('target/dev2/reference', 'target/dev2/reference-probes'),
                     ('.', 'target/dev2/probes')]:
    for semantic in (False, True):
        binary = build_probe(Path(root).resolve(), Path(folder).resolve(), semantic)
        if folder == 'target/dev2/reference-probes':
            copyfile(binary, Path('target/dev2') / binary.name)
            (Path('target/dev2') / binary.name).chmod(0o755)
PY
```

## Opt-in phase trace

Both trace control builds use the same fast rebuild settings. The primary
measurements use the workspace's ordinary ThinLTO release build. Use
separate target directories to keep those binaries intact.

```bash
(
    export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_INCREMENTAL=true
    cargo build --locked -p tep --release --features profile --target-dir target/dev2/trace
    cp target/dev2/trace/release/tep target/dev2/instrumented
    cargo build --locked -p tep --release --target-dir target/dev2/trace
    cp target/dev2/trace/release/tep target/dev2/control
)
TEP_PROFILE=target/dev2/example.json target/dev2/instrumented check examples/hello.tep
```

Only the feature build reads clocks and collects phase counters. Set
`TEP_PROFILE` to a dedicated output file for a normal CLI exit. The object
maps each stage to its call count and **inclusive** nanoseconds, plus
separate work counters. Nesting and overlapping workers preclude summing
all rows. The profile feature uses a mutex, so compare its cost with the
matched control. The external timer includes fork through process exit.
The residual outside main includes startup, exporting the trace and exit.
Clang's optimization and instruction selection share the codegen interval.
Use the independent launcher for version queries, which can exit in Clap.
On standalone checks `TEP_THREADS=1` selects serial checking. Omit the
variable for the automatic scheduler.

## Run and render

Choose a quiet system, one allowed performance core and one logical CPU
per physical core for scaling. The recorded set used four performance
cores and four efficiency cores. Heavy builds and timings were serialized
on a shared hardware lock. The local desktop and OS were still active.
These are warm-filesystem observations. No service was prewarmed for
direct or project comparisons.

```bash
lscpu -e=CPU,CORE,MAXMHZ
CPU=4 PHYSICAL_CPUS="4 0 2 6 8 9 10 11" LARGE=1 \
    bash benchmarks/v09/dev2/run.sh target/dev2/run-01
python3 benchmarks/v09/dev2/compiler_report.py --inputs target/dev2/run-01 --output local-run-01
```

The largest two checks can consume several GiB each. Omit `LARGE=1` to
skip them. The script stops if the output directory exists or a correctness
gate fails. Use [the individual commands](competition.md) or copy the
corresponding line from [run.sh](run.sh) for a narrower rerun. To regenerate
the committed CSV, Markdown and self-contained HTML using the archived data,
run `python3 benchmarks/v09/dev2/compiler_report.py` without arguments.
With Playwright Core and a local Chromium installation, set `BROWSER` to
its executable path and run `node benchmarks/v09/dev2/dashboard_test.cjs
benchmarks/v09/reports/linux-x64-dev2/index.html`.

### What is measured

- [Compiler and project boundaries](competition.md) cover GCC, Clang,
  rustc, Cargo, GNU Make with GCC and all three tep drivers. The generated
  programs and checked outputs, not a count of lines alone, define each
  unit of work. Commands, file sizes and digests accompany the raw trials.
- [Compiler phases](compiler.py) use one process per observation with
  two discarded rounds and seed 90317. The phase probe also discards its
  first call. Source generation, parsing prerequisites, cloning to restore
  consumed input and result destruction are outside each phase interval.
  The semantic check includes resolution, ownership and cleanup. The
  ownership recheck times verification of an already typed body.
- The historical single-file release sequence builds a new hello output,
  reuses it, then changes its message. Every output runs. The private
  arithmetic edit in the project matrix is a separate development build.
- The legacy editor protocol opens a valid document, replaces `42` with
  `true`, checks E0301 and its position, repairs it and shuts down. A
  separate REPL process must answer 21 before the timed expression returns
  42. [Multi-file sessions](sessions.py) include 8 or 64 modules, a
  same-length edit, an invalid edit and a repair. REPL loads include 512
  or 8,192 arithmetic operations in existing functions. Resident memory is
  sampled from procfs after repair or after the timed expression. These
  short runs describe scaling, without a claim about tail reliability.
- Worker trials keep the same set of CPUs available to all settings. The
  check has 32,768 dependent updates in 128 functions and a final caller.
  No code generation occurs. A worker limit of eight is also the physical
  core count here. Worker placement within the mask is the OS's choice.
- The census samples process-tree RSS separately from timing. Syscall
  counts include failed path probes. The profiler reads hardware events
  from a separate group. Summed resident pages may double-count shared
  mappings or miss short peaks.
- The [edit oracle](competition_oracle.py) compares 43 fixed edits and 64
  seeded projections. Rejected inputs leave existing executable bytes
  intact. The [test suite](../../../tools/tep/tests/incremental.rs) also
  covers interrupted publication, concurrent processes and symlink changes.

### Supporting experiments

[Allocation traffic](alloc.md), [ownership and cleanup](ownership.md),
[driver caching](backend.md) and [LLVM pruning](dce.md) each have separate
raw observations and reproduction steps. The
[progression archive](../results/linux-x64-dev2/progression.json.gz)
preserves the first reproduction, sampling histogram, experimental builds,
phase traces, timing helper transcripts and early trials. Values ending in
`_kib` are KiB. The early reproduction and successive check arrays use ms.
The remaining durations in the main archive and trace tuples use ns.
The intermediate non-LTO builds are exploratory and differ from the final
driver. The [inference repeat](inference.py) runs 40 more shuffled rounds
with a third probe that compiles the dev.1 inference source against dev.2.

```bash
flock target/dev2/hardware.lock python3 benchmarks/v09/dev2/inference.py \
    --cpu 4 --trials 40 --out target/dev2/inference-repeat.json
python3 -m unittest discover -s benchmarks/v09/dev2 -p '*_tests.py'
```
