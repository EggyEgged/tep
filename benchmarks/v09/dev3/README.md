# Native execution study · tep 0.9.0-dev.3

[Offline dashboard](../reports/linux-x64-dev3/index.html) ·
[All rows and regressions](../reports/linux-x64-dev3/REPORT.md) ·
[CSV](../results/linux-x64-dev3/measurements.csv) ·
[Raw trials](../results/linux-x64-dev3/raw.json.gz) ·
[Interpretation](../../../docs/performance/DEV3.md) ·
[Generated code](../../../docs/performance/CODEGEN.md) ·
[Additional studies](STUDIES.md) ·
[Ownership and construction probes](removal/README.md) ·
[Loop differential](loops.py)

## Superseded reserve experiment

The [initial dashboard](../reports/linux-x64-dev3/first.html),
[tables](../reports/linux-x64-dev3/FIRST.md) and
[trials](../results/linux-x64-dev3/first.json.gz) preserve the first
seven-way sweep. Passing a temporary vector header to the reserve helper
benefited local pushes. Applying the same strategy to borrowed receivers
grew the extension helper enough that the portable UTF-8 benchmark had a
call to `Vec.extend_from_slice` for every five- or seven-byte piece. Its
4,096-piece median rose from 45.61 µs on dev.2 to 59.77 µs. Disassembly
also showed more register saves across `memcpy` for variable-length text.
The revised compiler restricts the temporary to local element pushes. It
also recognizes a reserve followed by a pure scalar slice copy and emits
one checked bulk append. The corresponding rerun measured 40.60 µs
against 45.67 µs for dev.2 and 17.55 µs for GCC. The
[initial patch](../results/linux-x64-dev3/first.patch.gz)
reconstructs the first driver in a separate copy of the final source tree.
Use the final report for checkpoint counts.

For this archive, `dev3-final` matches `dev3-main` byte for byte on
all 28 compute links across the two profiles. Those 198 rows retain
their original measurements. The library and systems links changed.
All seven implementations ran again for those 318 rows, yielding
133,560 new trials and 83,160 retained trials in the final table.

The seven-way comparisons measure verified release IR compiled with
matched Clang flags. An additional driver change enabled the same loop
proofs when host object generation emits DWARF. All six exported IR
files stayed byte-identical. The [separate driver study](STUDIES.md)
checks the direct object path, where debug metadata and code placement
can change machine code. Do not combine the two sets of medians.

## Rebuild isolated controls

Use a Linux x86-64 checkout with both historical commits available. The
[original lab](../README.md) lists the compiler, LLVM and system dependencies.
The 86 kernels need SQLite and the normal hosted development libraries.
Use the same GCC, Clang, LLVM, rustc and libc for both stages. The study
uses Python 3.11 or later. Start from the repository root.

The original dev.2 working tree was uncommitted. Its isolated source,
driver and checksums live under the ignored local `target/dev3` directory.
For other checkouts, [the dev.2 patch](../results/linux-x64-dev3/dev2.patch.gz)
restores the build inputs on top of dev.1. It omits old reports and
documentation. The archive records the digests of the actual drivers. A local
rebuild in a different path or toolchain can have a different executable hash.

On a fresh checkout, run the following once. The commands deliberately use
new directories. Keep any existing reference trees, binaries and manifests
intact when reusing a prepared checkout.

```bash
set -eo pipefail
mkdir -p target/v09 target/dev2 target/dev3
test ! -e target/dev3/dev2
test ! -e target/dev3/dev2.sha256
mkdir target/v09/reference target/dev2/reference
git archive 783eb311e9629bcf88ccd798e3b5080610a0f8c3 | tar x -C target/v09/reference
git archive dc2dc0ab5a8f0ffa6a28225b235168853105e698 | tar x -C target/dev2/reference
for tree in v09 dev2; do
    (cd "target/$tree/reference" && cargo build --release --locked -p tep --target-dir ../baseline)
done
cp target/dev2/baseline/release/tep target/dev2/tep1
work=$(mktemp -d)
git archive dc2dc0ab5a8f0ffa6a28225b235168853105e698 | tar x -C "$work"
gzip -dc benchmarks/v09/results/linux-x64-dev3/dev2.patch.gz | (cd "$work" && git apply --no-index -)
mv -T "$work" target/dev3/dev2
(
    cd target/dev3/dev2
    cargo build --release --locked -p tep --target-dir ../baseline
    cp ../baseline/release/tep .
    find . -type f -print0 | sort -z | xargs -0 sha256sum > ../dev2.sha256
)
chmod -R a-w target/dev3/dev2 target/dev3/dev2.sha256
cargo build --locked --release -p tep
```

## Run the sweep

Choose four allowed, distinct physical cores using
`lscpu -e=CPU,CORE,SOCKET,MAXMHZ`. The first handles compute and library.
The systems group uses all four. The two stages share the same exclusive
`target/v09/.timing` lock as the original suite. Keep the host quiet,
including other builds. Reuse controls only with unchanged tools and
inputs. Every run ID must be new.

```bash
lab=benchmarks/v09/dev3
python3 -m unittest discover -s "$lab"
python3 -m unittest discover -s benchmarks/v09/harness
python3 "$lab/prepare.py" --id local-controls --cpus 4 0 2 6
python3 "$lab/sweep.py" --id local-native --controls local-controls \
    --trials 60 --batch-ms 0.5 --cpus 4 0 2 6
python3 "$lab/publish.py" --out target/dev3/published --id local \
    target/v09/runs/local-native/raw.json
```

`prepare.py` checks historical sources against Git or the dev.2 manifest,
then builds and verifies 36 group executables. `sweep.py` checks the shared
source hashes, tool versions and control binary hashes, builds and verifies
six candidate executables, then rechecks the frozen driver, runtime and
kernel hashes. The driver includes the standard library. The source tree
fingerprint records the checkout at build start, including tests.
Both stages retain group IR, native disassembly, build logs and timed and
allocation-counting binaries under `target/v09/runs/ID`. Add
`--cases vector_add dot_product` to the second stage for a focused run.
Use `--tep PATH` for a separate candidate. A partial JSONL journal after an
interruption is diagnostic only. The exporter requires every planned row
and a full permutation of the seven implementations in every round.

To evaluate a subsequent change, give the next candidate a fresh run ID
and add `--reuse local-native` to the sweep command. This still compiles
and verifies all selected candidate groups. It carries forward a complete
profile and group only when SHA-256 hashes match for all seven timed images
and all seven allocation links. Any change reruns the group for every
participant at every size. Reuse also requires identical controls, launcher
source, tool versions, host, CPU list, governors, case selection, batch
duration, trial count and shuffle schedule. The raw file preserves the
original metadata and executable hashes. The CSV marks the originating run.
Use the default command without `--reuse` for wholly independent trials.

To regenerate the archived tables without rerunning measurements, use
a separate output path. The offline browser test expects the full 516 rows,
Node, `playwright-core` in the module path and an installed Chromium browser.

```bash
python3 benchmarks/v09/dev3/publish.py --first --out target/dev3/replay --id replay \
    benchmarks/v09/results/linux-x64-dev3/first.json.gz
python3 benchmarks/v09/dev3/publish.py --out target/dev3/replay --id replay \
    benchmarks/v09/results/linux-x64-dev3/raw.json.gz
BROWSER=/path/to/chromium node benchmarks/v09/dev3/dashboard_test.cjs \
    target/dev3/replay/reports/replay/index.html
```

## Measurement contract

- [Compute](../profiling/compute.md), [library](../profiling/library.md)
  and [systems](../profiling/systems.md) retain their original domains.
  The main grid separates A (idiomatic), B (matched) and C (explicitly
  optimized) kernels. Application, deployment and tuning measurements
  stay outside this grid. Each tep version uses its own runtime, including
  its original allocation and panic paths. C uses O3 without contraction.
  Rust uses opt-level 3, one codegen unit and abort-on-panic. Clang runs
  the verified tep IR at O3. Native builds add the corresponding host CPU
  flag. See the archived build commands for exact options.
- All seven pass the independent Python models for lengths 0, 1, 2, 7,
  31, N, 2N and 4N and four more random lengths with varied seeds. These
  14,448 checks run on separate allocation-counting links. The timed
  driver also checks every warmup and the modulo-2⁶⁴ batch sum against
  the oracle at seed 913. Randomized sensitivity and placement tests
  are separate from this fixed-input grid.
- The [launcher](launch.c) dispatches a pre-shuffled sequence, waits for
  each child and records wall time and peak RSS before starting the next.
  Every timed trial is a fresh process. The same separately compiled
  [driver](../harness/driver.c) uses two warmup calls, then a monotonic
  in-process batch. Two independent three-call pilots calibrate each
  batch for 0.5 ms, with a minimum of one call. The shorter target
  accommodates 216,720 fresh processes. Small differences need longer
  batches and independent confirmation. Trial order uses seed 90317.
  Each row stores its permutation digits, indexed by the order of the
  seven result keys. The raw file includes all latency and counter samples.
- Trial medians include kernel construction and teardown. First-call
  latency, process wall time and hot batch averages are distinct. p95
  and p99 apply to batch averages across processes. CPU affinity limits
  migration. The raw file records governor, frequency, package temperature
  where available and system load. Readings after each row give context,
  without resolving frequency changes within an individual process.
- For sorted samples choose the largest one-based k satisfying
  `280 * sum(comb(n, i) for i in range(k)) <= 2**n`. Observations k and
  n+1−k bound one median. For 60 trials, these are 20 and 41.
  The union bound covers seven population medians with at least 95%
  probability under stable independent sampling. Divide the minimum
  competitor lower bound by the candidate upper bound and vice versa
  to bracket the ratio even when the fastest competitor changes. Require
  a strict interval on one side of 1 and at least 20 trials for a decision.
  No suite-wide correction is applied. Treat small leads and regressions
  as signals to reproduce on more placements and machines.
- Counters describe only user-mode work in the calling thread. The four
  events are cycles, instructions, branch misses and cache misses. Total
  branches and DRAM traffic are outside this group. Logical GB/s on copy
  and fill derives from the requested transfers. Missing counters stay
  blank. Extremely small RSS readings can reflect Linux
  page accounting. Allocator wrappers count direct allocation requests,
  including the full size passed to realloc. Group build times and
  stripped sizes repeat across kernels. The [methodology](../../../docs/performance/METHODOLOGY.md)
  covers the remaining boundaries. Dashboard budgets use explicit partial
  work models at 4.6 GHz, as in the [bottleneck study](../../../docs/performance/BOTTLENECKS.md).
  A measured total divided by a partial budget cannot predict a speedup.

## Linked assembly

The dashboard compares final x86-64 instructions from the timed compute
executables. [The extractor](disasm.py) reads symbol extents from `nm -nS`
and parses Intel-syntax GNU objdump output. It reports linked-image addresses,
their offsets modulo 64, byte extents and static instructions in short
backward branches. The displayed symbol can include a large dispatcher.
The stack estimate counts eight bytes per push and immediate stack
subtractions before the first call, branch or return. Dynamic stack use,
the return address, called functions and register spills require separate
inspection.

The construction excerpt looks inside `tep.doubles` for an integer-to-double
conversion loop and prefers a packed conversion. The other selectors look in
`compute` for packed double addition followed by a vector store, or for the
four-lane rotate with shuffle immediate 0x39, multiplication and addition.
They show the first matching compact loop. They omit other paths such as
scalar tails. A compiler without that pattern is absent from the selector.
This analysis runs only on linked objects after compilation. Use
[CODEGEN.md](../../../docs/performance/CODEGEN.md) for interpretation
and [MODES.md](../../../docs/performance/MODES.md) for driver experiments.
