# dev.4 performance laboratory

[Study](../../../docs/performance/DEV4.md) · [Memory](../../../docs/performance/MEMORY.md) · [Offline dashboard](../reports/linux-x64-dev4/index.html) · [Ledger](../reports/linux-x64-dev4/REPORT.md) · [Trials](../results/linux-x64-dev4/raw.json.gz)

## Reference and reproduction

The original checkout was clean at `2e1633dd36b6ed99931d8aa15a8a0d12d259fee0`.
Before changing any files the lab copied the index and working files,
including non-ignored untracked paths, both compiler profiles, compiler
libraries and the distribution directory. The local read-only copy lives
at `target/dev4/base`. The manifest is `target/dev4/base.sha256`.
The original release driver SHA-256 is
`83adde7a0e6b0e7b5cdc0996b0661bf40043a7e56d90b842d4b4af42a1f0608d`.

On a new checkout without this snapshot, rebuild the dev.3 **source**
reference below. It can differ in binary identity because of build paths,
installation snapshots and tool versions. Use the original distribution
driver when available. The manifest of a minimal rebuild will differ.

```sh
set -eu
base=target/dev4/base
mkdir -p target/dev4
mkdir "$base"
git archive 2e1633dd36b6ed99931d8aa15a8a0d12d259fee0 | tar -x -C "$base"
cargo build --locked --release -p tep --manifest-path "$base/Cargo.toml" --target-dir target/dev4/ref-build
mkdir -p "$base/target/release"
cp target/dev4/ref-build/release/tep "$base/target/release/tep"
(cd "$base" && find . -type f | LC_ALL=C sort | xargs -d '\n' sha256sum >../base.sha256)
chmod -R a-w "$base" target/dev4/base.sha256
```

Use Linux x86-64 with glibc, Python 3.11+, LLVM including opt,
Clang, GCC, rustc, binutils, SQLite, Node and the
[application dependencies](../README.md). Use a fresh run ID.
Adjust the CPU lists for another machine. Programs use the system
allocator. Keep power settings stable and other compilations idle.
Do not time the sanitizer links.

```sh
p=benchmarks/v09/dev4
cargo build -p tep --release --locked
python3 "$p/check_heap.py"
python3 "$p/numeric.py"
python3 tests/runtime/text_differential.py
bash "$p/objects.sh"
python3 "$p/study.py" controls --id repeat
python3 "$p/study.py" time --id repeat --cpus 4 0 2 6 --trials 30 --batch-ms .5
python3 "$p/study.py" memory --id repeat
python3 "$p/layout.py" --id repeat
python3 "$p/extras.py" cache --id repeat
python3 "$p/extras.py" apps --id repeat
python3 "$p/extra_rss.py" --id repeat
python3 "$p/peak_repeat.py" --id repeat | gzip -n > target/dev4/repeat/peak-repeat.json.gz
```

The shared lock serializes these phases. Each run retains commands,
compiler identities, executable digests, IR, disassembly, oracles and
raw process samples under `target/dev4/<id>`. The main output is
`raw.json.gz`. The two extra runs write their own `raw.json.gz`
files under `extra-cache` and `extra-apps`. The extra RSS pass replays those
binaries, verifies digests and writes `complete.json.gz` in each directory.
The archived copies of these complete files are
named `cache.json.gz` and `apps.json.gz`.
Run `python3 benchmarks/v09/dev4/publish.py` and then
`python3 benchmarks/v09/dev4/regressions.py` to regenerate both ledgers,
CSV and offline HTML from the **archived** results. Use a separate
copy of the reports and results directories to publish a different run.
The browser test accepts the dashboard path and uses Playwright Core
with a local Chromium executable specified by `BROWSER`.

### Build and correctness studies

```sh
p=benchmarks/v09
d=target/dev4
python3 "$p/harness/phases.py" "$d/base" "$d/old-probe"
python3 "$p/harness/phases.py" . "$d/new-probe"
python3 "$p/dev3/latency.py" --baseline "$d/base/target/release/tep" \
  --baseline-probe "$d/old-probe/target/release/probe" \
  --candidate-probe "$d/new-probe/target/release/probe" --trials 30 \
  --helper "$HOME/.codex/skills/optimize/scripts/bench_compare.py" --out "$d/repeat/latency.json.gz"
cargo build --release --locked --features profile -p tep --target-dir "$d/profile"
python3 "$p/dev4/profile.py" > "$d/repeat/private.json"
mkdir "$d/repeat/loop-ref"
ln -s "$PWD/$d/base/target/release/tep" "$d/repeat/loop-ref/tep"
ln -s "$PWD/$d/base/runtime" "$d/repeat/loop-ref/runtime"
python3 "$p/dev3/loops.py" --snapshot "$d/repeat/loop-ref"
BASELINE="$d/base/target/release/tep" bash "$p/dev3/check_modes.sh"
python3 "$p/dev3/check_targets.py"
python3 "$p/harness/sanitize.py" --fuzz 4
python3 -m unittest discover -s "$p/dev4"
```

The archived latency experiment uses the published dev.3 phase probe
and a freshly built dev.4 probe. In that file the existing harness's
positional keys `dev2` and `dev3` mean dev.3 and dev.4 respectively.
Verify their compiler hashes under `sha256`. The helper is optional for
the suite, used here to independently time a fresh build and execute
its output. Also run the [project checks](../../../docs/project/validation.md).

## Protocol and limitations

* The 86 unchanged workloads, Python models and compilation boundaries
  follow the [existing method](../../../docs/performance/METHODOLOGY.md).
  Five implementations × two profiles × 86 kernels × 12 input shapes
  give 10,320 checks before timed trials. Each timed batch consumes
  results. Python seed 90317 shuffles each round, input seed 913 stays
  fixed. The first two calls warm the driver. Report the first call
  separately. Pilot timing chooses counts per implementation targeting
  0.5 ms, with at least one call. There are 30 independent processes
  per implementation per row. Short batches and 30 samples give limited
  tail precision. Do not interpret p99 as service latency.
* On Linux the driver groups user-mode cycles, instructions, branch misses
  and cache misses via perf_event_open on the calling thread. It discards
  multiplexed or incomplete groups. Threads, child processes and kernel
  work can dominate systems workloads. Missing data is unavailable.
* RSS comes from 20 additional interleaved fresh processes per implementation
  with exactly three calls, order seed 90318. See [memory definitions](../../../docs/performance/MEMORY.md)
  for wrapper limits. The independent three-run heap ranges are empirical,
  not confidence intervals. Zero unknown frees cannot prove complete coverage.
* The existing sign interval gives at least 99% coverage per median,
  hence at least 95% simultaneously for the five medians of one metric
  in one row under independent stationary sampling. Compare endpoints,
  including minima across controls. Require strict separation. No family-wise
  claim across metrics or rows. Count identical constant heap readings
  as ties, and overlapping time/RSS intervals as open. An unavailable
  input prevents a joint victory. Positive ratios divide control by dev.4.
* The placement diagnostic relinks both tep objects with 0, 64, 144,
  256 or 512 bytes of unreachable text before the kernel and retains
  the exported symbol addresses. It covers every time loss plus five
  branch-sensitive workloads at 2N. Each of 20 rounds varies the input
  seed and shuffles all ten links. Medians are sensitivity checks only.
* Extra cases never affect the 516-row counts. The response cache uses
  1,024 slots and a seeded 32-bit recurrence. Each update copies and
  publishes 1–65,536 initialized bytes and replaces the old allocation.
  The skewed distribution routes seven of eight updates to 64 hot slots.
  The oracle sums the weighted last bytes of survivors. The census
  repeats whole cache lifetimes 1, 8 and 32 times in a process. The CLI
  supplement uses existing oracles at 1×, 4× and 16× with real files and
  startup, including exact stdout and invalid-input gates. Additional
  startup tests use the existing deployment driver. Supplement RSS comes from
  a separate 20-round pass with the same inputs and verified programs.
  The response cache uses three calls for RSS. The other processes
  execute one complete command. All supplemental results stay outside
  the main scoreboard.

### Sensitivity and diagnostics

```sh
p=benchmarks/v09/dev4
python3 "$p/oracle.py" --id repeat
python3 "$p/codegen.py" --id repeat
python3 "$p/sensitivity.py" --id repeat --cpus 4 10 --tcmalloc /usr/lib/libtcmalloc_minimal.so.4
```

The [portable sensitivity run](../results/linux-x64-dev4/sensitivity.json.gz)
uses 24 shuffled five-way rounds of 16 calls at 2N, varying seeds between
rounds. CPU 4 and CPU 10 are different core types on this package.
TCMalloc is an optional preload applied to **all** participants on CPU 4.
The allocator also affects the tiny wait4 parent. Use this diagnostic for
timing sensitivity and keep its footprint separate. The primary study
uses glibc throughout. A second independent machine was unavailable.

The [pilot archive](../results/linux-x64-dev4/pilots.json.gz) records
exploratory steps during implementation. For async runs keys end in
the systems workload ID. Timing vectors are per-call ns, cycles,
instructions, branch misses and cache misses when scheduled. Allocation
pairs are requests and cumulative bytes. The stages in order are base,
wake, direct, task, cancel and queue. These 11-round probes on CPU 6
overlap development work. The numeric SIGPROF histograms include
unsymbolized shared-library calls. Use the complete release rerun for
speed and memory claims. Intermediate builds are not distribution artifacts.
