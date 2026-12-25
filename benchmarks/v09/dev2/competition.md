# Compiler comparisons and differential builds

Run from the repository root on Linux x86-64 with Python 3.11+, GCC, Clang,
LLVM tools, binutils, Make, rustc and Cargo. Use the locked compiler dependencies.
Application controls also need GLib, yyjson, pkg-config and cached serde_json
dependencies. Check the [existing workload contracts](../../../docs/performance/METHODOLOGY.md).
The programs stay local and package resolution runs offline.

## Prepare independent drivers

Keep both archived versions immutable. The [dev.1 instructions](../README.md)
prepare 0.8 in `target/v09/{reference,baseline}`. For a **new** dev.1 reference
tree run the following once. An existing directory stops extraction.

```bash
set -eo pipefail
mkdir -p target/dev2
mkdir target/dev2/reference
git archive dc2dc0a | tar -x -C target/dev2/reference
(cd target/dev2/reference && cargo build --release --locked -p tep --target-dir ../baseline)
cp target/dev2/baseline/release/tep target/dev2/tep1
```

In a prepared tree, build and identify the candidate. Check each version
before assigning a published label. The reference archive also supplies
the matching runtime for isolated links. Use `--tep08`, `--tep1`, `--tep`,
`--reference08` and `--reference1` to override locations in `competition.py`.

```bash
cargo build --release --locked -p tep
target/v09/baseline/release/tep --version
target/dev2/tep1 --version
target/release/tep --version
lscpu -e=CPU,CORE,MAXMHZ
lab=benchmarks/v09/dev2
lock=target/dev2/hardware.lock
python3 -m unittest discover -s "$lab" -p competition_tests.py
flock "$lock" python3 "$lab/competition_oracle.py" --out target/dev2/oracle.json
flock "$lock" python3 "$lab/competition_census.py" --cpu 4 --out target/dev2/census.json
```

## Sample separate compilation boundaries

Use a quiet host. Substitute an allowed physical core for CPU 4. Use distinct
output paths on repeats. Trials are serialized and include two discarded
warmups. Each round shuffles participants with seed 90317. The order within a
participant stays fixed to preserve build history. No cache flush or daemon
is involved. Filesystem and installed tool caches may be warm.

```bash
measure_compilers() {
    flock "$lock" python3 "$lab/competition.py" --cpu 4 --trials 20 "$@"
}
measure_compilers --out target/dev2/hello.json --metrics all
measure_compilers --out target/dev2/arithmetic.json --cases arithmetic \
    --metrics project_dev unchanged comment private signature
measure_compilers --out target/dev2/graphs.json --cases modules packages \
    --modules 8 --metrics project_dev dependency relink
measure_compilers --out target/dev2/types.json --cases generics --instances 256 \
    --metrics check clean_release generic
measure_compilers --out target/dev2/scale.json --cases scale --metrics check \
    --lines 10 100 1000 10000 50000 100000
measure_compilers --out target/dev2/apps.json --cases flow calc search wordfreq parstats jsonfmt \
    --metrics clean_release project_release
```

A quick smoke test can use `--warmup 1 --trials 1`. The optional largest
scales use `--lines 500000 1000000`. Check available memory before selecting
them. Use `--compilers tep1 tep gcc clang rustc` for a direct-only subset.
The default case is hello. The default metrics cover startup, diagnostic,
check, object, link, both direct clean builds, project development build and
unchanged project rebuild. A requested edit always seeds the project with
a fresh development build, even when that seed is outside the selected rows.

| JSON metric | Timed interval and correctness gate |
|---|---|
| `startup` | Fresh driver through successful `--version` and byte-exact output, including dispatch and printing. |
| `check` | Direct `tep check`, C `-fsyntax-only` or rustc `--emit=metadata`. C performs name and type checks. Ownership, safety and diagnostic guarantees differ. Use the standalone frontend phase probe for parsing alone. |
| `diagnostic` | From fork through the first complete stderr line containing `missing_value` in an appended invalid function. Exit code 1 and a compiler error are required. `exit_ns`, CPU and RSS include the remaining shutdown. |
| `object` | Fresh source through a validated release ELF relocatable object. Rust uses one codegen unit. |
| `link` | A fresh link from that object, including the matching precompiled tep host object. Rust has no standalone row here. |
| `clean_dev`, `clean_release` | Direct command through successful exit with a runnable executable in a new directory. |
| `project_dev`, `project_release` | Fresh tep project, Cargo package or Make build. Make uses GCC, separate object compilation and linking. Cargo builds its dependencies. |
| `unchanged`, `comment`, `private`, `signature`, `generic`, `dependency` | Rebuild the same project in that order for the selected applicable changes. Each new version preserves preceding selected edits. Only changed files are rewritten. |
| `relink` | GNU Make recreates a deleted executable with retained objects and archives. |
| `run_*` | Separate fresh process through exit, including startup and any file access for each clean native build. |

All listed native outputs are executed. Success requires status zero and
byte-exact stdout. The independently compiled CLIs also exercise invalid input
during warmup. Failed builds, mismatches or incomplete samples abort export.
Compiler commands, digests, source sizes, line counts, sample order, CPU set
and trial arrays are embedded. `ns` uses CLOCK_MONOTONIC from a small launcher.
`cpu_ns` includes waited descendants and uses microsecond-resolution wait4
accounting. Linux `peak_kib` is the largest individual high-water mark.
`binary_bytes` counts the unstripped file, including debug information.
For fresh source-processing throughput use `source_bytes * 1e9 / ns`. Compare
the same metric, workload, N and boundary. Apply the existing median interval
policy only for eligible comparisons with at least 20 rounds. Intervals on
the same host can reflect thermal drift and scheduler noise.

Development uses O0, release O3. All three languages request native debug
information in both profiles. The target is generic host x86-64 with each
driver's standard linker policy. Section garbage collection is explicit for
C and tep. Library placement, runtime checks, startup code and the amount of
DWARF emitted vary. Cargo and Make use their normal incremental mechanisms.
Direct GCC, Clang and rustc never stand in for incremental project builds.
The JSON Rust control requires Cargo. The module and package cases use only
project commands. Unsupported cells are omitted.

## Workload shape

- `hello` prints the same UTF-8 line. `arithmetic` changes a private bias,
  then adds an argument to a public function and updates its caller.
- `scale` generates N dependent bounded integer updates across functions
  with at most 256 updates per function. The final residue is checked in
  Python. N counts operations. The recorded `lines` includes the surrounding
  function definitions and calls. `flow` exercises nested loops with branches,
  early exits and skipped iterations.
- `generics` passes N distinct nominal record types through one generic pair
  constructor in tep and Rust, or through N corresponding C macro expansions.
  A body edit changes every bonus and therefore the checksum.
- `modules` imports N local helper modules. `packages` uses N path libraries
  in a workspace and selects the dependent application. The C equivalents
  have separate translation units and one archive per package. Editing one
  dependency changes the sum by one.
- `calc`, `search`, `wordfreq`, `parstats` and `jsonfmt` reuse the dev.1
  CLI fixtures, error oracles and tested input domains. They exercise command
  processing, file search, collections, parallel work and JSON. Complete tep
  implementations include additional features. C uses installed libraries,
  while clean Cargo JSON builds include compilation of serde_json.

## Independent oracle and census

`competition_oracle.py` uses the same absolute source paths for clean dev.1,
clean candidate and persistent candidate runs. It checks status, diagnostics,
spans, successful MIR and LLVM IR, program output and the DWARF line table.
Candidate binaries must also match byte-for-byte between clean, edit and
repeat builds. Rejected builds must leave existing output intact. The fixed
cases include same-size changes with restored mtimes, Unicode, whitespace,
shadowing, configuration and profile changes, generic, trait and macro edits,
and deleted or renamed modules. An additional 64 seeded projection cases
exercise branches, partial moves, repair and sibling accesses. Use
`--trials 0` for fixed cases only. Hashes of path-bearing output may differ
between independent runs.

`competition_census.py` observes fresh, unchanged and edited development
builds of hello plus two direct checks. `--release` changes the build profile.
Three shuffled rounds run by default. User-mode perf counters inherit into
descendants. Missing or multiplexed observations are null. The observer
samples each process's resident pages under /proc, sleeping 100 µs between
scans. `tree_peak_kib` is the largest sampled sum. This can miss short peaks
and double-count shared pages. Compare it with `wait4_peak_kib` separately.
A second Linux x86-64 run counts syscall entries, successful execs and new
tasks in the launched child tree. File categories are selected syscall
families and include failed attempts. Restricted tracing yields null.
Neither observer supplies benchmark timings.
