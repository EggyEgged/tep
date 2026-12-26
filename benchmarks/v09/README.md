# tep performance lab

## Concurrency and networking · 0.9.0-dev.6

[Reproduction](dev6/README.md) · [Study](../../docs/performance/DEV6.md) · [Dashboard](reports/linux-x64-dev6/index.html) · [All rows](reports/linux-x64-dev6/REPORT.md) · [Worker and service trials](reports/linux-x64-dev6/SUPPLEMENT.md) · [Regressions](reports/linux-x64-dev6/REGRESSIONS.md) · [CSV](results/linux-x64-dev6/measurements.csv) · [Trials](results/linux-x64-dev6/raw.json.gz)

## Algorithms and standard library · 0.9.0-dev.5

[Reproduction](dev5/README.md) · [Results and limits](../../docs/performance/DEV5.md) · [Interactive dashboard](reports/linux-x64-dev5/index.html) · [All rows](reports/linux-x64-dev5/REPORT.md) · [Adverse results](reports/linux-x64-dev5/REGRESSIONS.md) · [CSV](results/linux-x64-dev5/measurements.csv) · [Trials](results/linux-x64-dev5/raw.json.gz)

## Runtime and memory · 0.9.0-dev.4

[Reproduction](dev4/README.md) · [Results and limits](../../docs/performance/DEV4.md) · [Interactive dashboard](reports/linux-x64-dev4/index.html) · [Regression ledger](reports/linux-x64-dev4/REPORT.md) · [CSV](results/linux-x64-dev4/measurements.csv) · [Trials](results/linux-x64-dev4/raw.json.gz)

## Native execution · 0.9.0-dev.3

[Reproduction](dev3/README.md) · [Results and limits](../../docs/performance/DEV3.md) · [Interactive dashboard](reports/linux-x64-dev3/index.html) · [Regression ledger](reports/linux-x64-dev3/REPORT.md) · [CSV](results/linux-x64-dev3/measurements.csv) · [Trials](results/linux-x64-dev3/raw.json.gz)

## Compiler and incremental builds · 0.9.0-dev.2

[Reproduce the compiler comparison](dev2/README.md) · [Results and limits](../../docs/performance/DEV2.md) · [Interactive dashboard](reports/linux-x64-dev2/index.html) · [Tables](reports/linux-x64-dev2/REPORT.md) · [CSV](results/linux-x64-dev2/measurements.csv) · [Trials](results/linux-x64-dev2/raw.json.gz)

## Original performance laboratory · 0.9.0-dev.1

The commands below describe the original study at `dc2dc0a`. Use that
revision for the original candidate and fresh output names for any rerun.

[Checkpoint results](../../docs/performance/RESULTS.md) · [Offline dashboard](reports/linux-x64-dev1/index.html) · [All rows](reports/linux-x64-dev1/REPORT.md) · [CSV](results/linux-x64-dev1/measurements.csv) · [Trials](results/linux-x64-dev1/raw.json.gz)

Open the downloaded HTML file directly in a browser. Everything it needs is
embedded. The CSV contains one row per implementation per configuration.
The gzip file expands to a JSON array of complete runs. Retain that file
when comparing future checkpoints. Every reported ratio uses rival time
divided by current tep time. Read the [methodology](../../docs/performance/METHODOLOGY.md)
before combining or quoting results.

## Prepare the two trees

Run these commands from the repository root on Linux x86-64. Use a checkout
with the 0.8 commit in its Git history. Tools include Python 3.11+, a locked
Rust workspace toolchain with the Cargo dependencies cached, Clang and LLVM
including opt, llvm-profdata, llvm-ar, llvm-strip, wasm-ld and LLD, GCC,
GNU binutils, glibc development files, SQLite, Node and pkg-config.
The C application controls use GLib and yyjson. Rust JSON uses the cached
serde_json package. Static builds require the static system libraries.
For Wasm, install a matching Rust Wasm standard library or set
`TEP_WASM_SYSROOT` to an unpacked wasm32-wasip1 sysroot. Use the versions
in the [baseline](../../docs/performance/BASELINE.md) for closest reproduction.

```bash
set -eo pipefail
base=783eb311e9629bcf88ccd798e3b5080610a0f8c3
mkdir -p target/v09
mkdir target/v09/reference
git archive "$base" | tar -x -C target/v09/reference
(cd target/v09/reference && cargo build --locked -p tep --release --target-dir ../baseline)
cargo build --locked -p tep --release
target/v09/baseline/release/tep version --verbose
target/release/tep version --verbose
export TEP_HOME="$PWD/target/v09/lab-home"
lab=benchmarks/v09
python3 -m unittest discover -s "$lab/harness"
```

The preparation step deliberately fails if the reference directory already
exists. In a prepared tree, start with the version checks. The drivers embed
library sources. The runner checks archived sources against Git and links
each kernel with the matching host runtime. Custom paths can be supplied
via `--baseline`, `--reference` and `--tep`.

## Verify, measure and export

Use a quiet host. Inspect `lscpu -e=CPU,CORE,SOCKET,MAXMHZ` and substitute
four allowed physical cores for the list below. Single-thread kernels and
the toolchain run on the first one. The runner serializes work on a lock
under `target/v09`. Keep unrelated builds and tests out of the timing
window. Results, build logs, checksums, tep LLVM IR, disassembly and raw
trials live in `target/v09/runs/ID`. An existing ID is never reused.
Choose a fresh suffix for later runs. A partial file after a crash is for
diagnosis only.

```bash
python3 "$lab/harness/sanitize.py" --tep target/v09/baseline/release/tep \
    --runtime target/v09/reference/runtime --fuzz 2
python3 "$lab/harness/sanitize.py" --fuzz 4
python3 "$lab/profiling/equivalence.py" target/v09/baseline/release/tep target/release/tep
python3 "$lab/profiling/text.py" target/v09/baseline/release/tep target/release/tep
python3 "$lab/profiling/decimals.py" target/v09/reference .
python3 "$lab/harness/run.py" --id smoke-local --groups compute --verify-only \
    --cases integer_mix memory_copy --fuzz 8
```

These commands reproduce the published design with fresh IDs. The full
run includes thousands of processes and loopback connections. No external
network service is needed.

```bash
measure_tep() {
    python3 "$lab/harness/run.py" --trials 20 --batch-ms 2 --fuzz 4 --cpus 4 0 2 6 "$@"
}
measure_tep --id portable-local --profiles portable
measure_tep --id native-local --profiles native
measure_tep --id toolchain-local --groups compiler editor deployment
measure_tep --id semantics-local --groups semantics
measure_tep --id apps-local --groups apps --profiles portable native
measure_tep --id tuning-local --groups compute --profiles o2 lto static pgo \
    --cases integer_mix vector_add matrix_transposed heapsort --sizes 1
for profile in portable native; do
    python3 "$lab/harness/run.py" --id "repeat-$profile-local" --profiles "$profile" \
        --groups compute library --trials 60 --batch-ms 6 --cpus 4 \
        --cases integer_mix float_recurrence harmonic_oscillator memory_copy \
            memory_fill heapsort sort_dedup format_interpolate
done
python3 "$lab/harness/run.py" --id repeat-enums-local --profiles native --groups library \
    --cases binary_heap option_result --cpus 4 --trials 60 --batch-ms 6
python3 "$lab/harness/run.py" --id repeat-semantics-local --groups semantics \
    --cpus 4 0 2 6 --trials 60 --sizes 4
python3 "$lab/harness/run.py" --id repeat-deployment-local --groups deployment \
    --cpus 4 --trials 60 --batch-ms 10
python3 "$lab/profiling/sensitivity.py" target/v09/runs/portable-local --id vary-seed-local
python3 "$lab/profiling/inspect_build.py" target/v09/runs/portable-local target/v09/diagnostics-local
python3 "$lab/harness/report.py" --id local-1 --out target/v09/published \
    target/v09/runs/{portable,native,toolchain,semantics,apps,tuning,repeat-portable,repeat-native,repeat-enums,repeat-deployment,repeat-semantics,vary-seed}-local/raw.json
```

For a fast focused measurement use `--groups library --cases vec_growth
--sizes 1`. To compare historical runs, give the exporter several JSON
or JSON.gz inputs with unique run IDs. Results stay separate by run,
profile, class and size. `--fail-on-regression` writes all reports, then
returns failure for any confirmed time regression against 0.8 or a resource
flag. For a deterministic export of the archived checkpoint use a fresh ID.

```bash
python3 "$lab/harness/report.py" --id replay --out target/v09/published \
    --progression "$lab/results/progression.json.gz" "$lab/results/linux-x64-dev1/raw.json.gz"
```

## Profiles and experiments

- [Compute](profiling/compute.md) documents 33 arithmetic, algorithm and
  storage workloads. [Library](profiling/library.md) covers 31 collection,
  abstraction and text kernels. [Systems](profiling/systems.md) covers 22
  concurrency and OS kernels, plus complete application controls.
- [Editor](profiling/editor.md) and [deployment](profiling/deployment.md)
  define interactive and launch boundaries. The Rust probe in
  [phases.rs](harness/phases.rs) calls the compiler's public APIs directly.
- [Diagnostics](results/diagnostics.json) record static optimizer remarks,
  stack and allocator observations. [Intermediate trials](results/progression.json.gz)
  retain pre-edit measurements, instruction samples and discarded attempts.
  The [baseline ledger](../../docs/performance/BASELINE.md) maps stage labels
  to edits. Intermediate compiler binaries are local build artifacts.

The [layout experiment](results/layout.json.gz) relinks unchanged Linux
objects with an unused section at five positions. Run the following after
the portable and native runs. The experiment accepts directory names
`portable` and `native` under a common parent.

```bash
mkdir target/v09/layout-local
ln -s ../runs/portable-local target/v09/layout-local/portable
ln -s ../runs/native-local target/v09/layout-local/native
python3 "$lab/profiling/layout.py" target/v09/layout-local --cpu 4 >target/v09/layout-local/trials.json
```

To reproduce baseline profiling alone, use the isolated 0.8 tree. The
SIGPROF helper requires Linux x86-64 and a single-thread unstripped executable.
Sample only your own test binaries. Run each measurement in isolation.

```bash
python3 "$lab/harness/phases.py" target/v09/reference target/v09/probes/local08
taskset -c 4 python3 "$lab/profiling/initial.py" target/v09/initial-local \
    target/v09/baseline/release/tep target/v09/probes/local08/target/release/probe target/v09/reference
taskset -c 4 python3 "$lab/profiling/progression.py" target/v09/initial-local \
    target/v09/baseline/release/tep target/release/tep
clang -O3 "$lab/profiling/bandwidth.c" -o target/v09/bandwidth-local
taskset -c 4 target/v09/bandwidth-local
```
