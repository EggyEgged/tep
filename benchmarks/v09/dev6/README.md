# Concurrency and networking laboratory · 0.9.0-dev.6

[Findings](../../../docs/performance/DEV6.md) · [Offline dashboard](../reports/linux-x64-dev6/index.html) · [516 comparisons](../reports/linux-x64-dev6/REPORT.md) · [Applications](../reports/linux-x64-dev6/SUPPLEMENT.md) · [Regression ledger](../reports/linux-x64-dev6/REGRESSIONS.md) · [Raw results](../results/linux-x64-dev6) · [Validation](../results/linux-x64-dev6/validation.json)

The primary score uses the original 86 kernels, three sizes and two
profiles. Replay, placement, scheduling, HTTP and application samples
have their own denominators. Everything in this lab runs locally. Bind
servers only to loopback. The benchmark controls implement narrow fixture
domains and should never be exposed as services.

## Preserve and restore the reference

The checkout at HEAD `2e1633dd36b6ed99931d8aa15a8a0d12d259fee0`
already contained both dev.4 and dev.5. The read-only local copy in
`target/dev6/base` holds that working state, the native debug and release
compilers, libraries, hosted sources, previous measurements and distribution
archives. It excludes Git internals and disposable build caches.
The [manifest](../results/linux-x64-dev6/dev5-original.sha256.gz)
decompresses to `target/dev6/base.sha256`. Its SHA-256 is
`880458e347d0055167562e8d986ac5ad202c7cc7c4a987da9ab6cc5fddd218f2`.
The release compiler digest is
`d0a3d8b3d571cc23fdac7f949d8978a2b483f055f8a25ba317ef72120f3f1665`.
Use `(cd target/dev6/base && sha256sum --check --quiet ../base.sha256)`
to verify that local copy.

On another machine, reconstruct the earlier roots using the reference
sections of the [dev.5 lab](../dev5/README.md#preserve-the-references)
and its linked instructions. Restore dev.5 into a **new** directory as
follows. The separate source manifest was verified after extraction.
Rebuilding can change binary hashes when paths or tools differ.

```bash
set -eo pipefail
d=target/dev6
base=$d/base
archive=$PWD/benchmarks/v09/results/linux-x64-dev6
mkdir -p "$d"
mkdir "$base"
git archive 2e1633dd36b6ed99931d8aa15a8a0d12d259fee0 | tar -x -C "$base"
tar -xzf "$archive/dev5-overlay.tar.gz" -C "$base"
(cd "$base" && gzip -dc "$archive/dev5-sources.sha256.gz" | sha256sum --check --quiet -)
cargo build --locked -p tep --release --manifest-path "$base/Cargo.toml" --target-dir "$d/ref-build"
mkdir -p "$base/target/release"
cp "$d/ref-build/release/tep" "$base/target/release/tep"
(cd "$base" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum >../base.sha256)
chmod -R a-w "$base" "$d/base.sha256"
```

## Run on Linux x86-64

Use glibc, LLVM with opt and Clang, GCC, binutils, Cargo and Rust 2024,
Python 3.11+, SQLite with JSON functions, GLib, yyjson, libevent, llhttp,
Node and the Rust crates pinned in the four subdirectories. The host had
GCC 16.2.1, Clang 23.1.7, rustc 1.100.1, GNU ld 2.47 and Node 26.15.1.
Cargo runs offline here. Provision dependencies before starting. The
compiler latency and standalone CLI checks use the optimize skill's
`bench_compare.py` helper. Adjust paths and CPU numbers for your host.
CPU 4 runs serial workloads. CPUs 4, 0, 2 and 6 run systems kernels.
The machine exposes 12 logical CPUs. Leave unrelated jobs idle. The
measurement programs share `target/dev6/measure.lock`. Run each command
to completion. Use fresh IDs to preserve previous trials.

```bash
set -euo pipefail
p=benchmarks/v09/dev6
d=target/dev6
id=repeat
helper=$HOME/.codex/skills/optimize/scripts/bench_compare.py
cargo build --locked --workspace
cargo build --locked --release -p tep
python3 -m unittest discover -s "$p"
python3 "$p/async/model.py"
python3 "$p/sync/model.py"
python3 "$p/matrix.py" controls --id "$id"
bash "$p/measure.sh" "$id"
bash "$p/apps/measure.sh" "applications-$id"
python3 benchmarks/v09/harness/phases.py "$d/base" "$d/old-$id"
python3 benchmarks/v09/harness/phases.py . "$d/new-$id"
flock "$d/measure.lock" python3 benchmarks/v09/dev3/latency.py \
  --baseline "$d/base/target/release/tep" \
  --baseline-probe "$d/old-$id/target/release/probe" \
  --candidate-probe "$d/new-$id/target/release/probe" \
  --trials 30 --helper "$helper" --out "$d/$id/latency.json.gz"
```

The latency harness retains the field names `dev2` and `dev3` for the
first and second positions. They identify dev.5 and dev.6 here. Check its
`sha256` map. [The line study](spans.py) accepts named portable systems
directories. Compare the frozen and final links using
`python3 "$p/spans.py" --output "$d/$id/lines.json" dev5="$d/$id/portable-systems/dev5" tep="$d/$id/portable-systems/tep"`.
The archived intermediate profiles came from separate experimental builds.

## Why two complete runs are available

The [first candidate](../results/linux-x64-dev6/before-callbacks) exposed
four parallel reduction regressions. The final driver specializes stateless
parallel callbacks. All 516 historical rows were measured again, including
their memory and replay stages. Only the prebuilt controls were reused.
The secondary probes use identical linked code where the change cannot
apply. [The image check](compare_images.py) rebuilds the worker, server,
task API, encoder and parallel CLI and compares SHA-256, including the
scheduler IR, kernel and host objects. [Digests](../results/linux-x64-dev6/identical.json)
document the comparison. The direct runtime probes do not call the checker.
To study the first compiler, use a separate copy of the dev.6 source tree
and apply `before-callbacks/restore.patch` from the result directory with
`git apply` at that copy's root. The resulting product source digest is
`45ce0950327ae88765668a0549d93ffcbf0234fc03254164163cabe129dceff1`.

## What each observation includes

* [The driver](matrix.py) checks compiler digests, source manifests,
  unchanged workload inputs and the linked measurement images.
  Twelve exact oracle inputs per kernel, profile and implementation
  give 20,640 preflight checks. LLVM opt verifies tep IR before the
  Clang O3 build. GCC and Clang compile C at O3. All three disable FP
  contraction. Rust uses opt-level 3, one codegen unit and panic abort.
  Native adds host CPU targeting. Build records retain flags and sizes.
* Each implementation runs in a separate process. Input seed 913 and
  shuffle seed 90317 define 30 rounds. The driver measures the first
  call separately and warms up twice before timing calibrated batches
  targeting 0.5 ms. It checks all results, including warmups. The
  p95 and p99 columns are interpolated quantiles of per-call batch means.
  Use the service studies for request latency.
* Hardware counters count scheduled userspace activity of the calling
  thread. They miss kernel, worker and subprocess work. The small
  [launcher](launch.c) records process user and system CPU time, context
  switches, faults and wall time including process creation and exit.
  A separate 20-round run measures peak RSS. Three one-call probes
  report requested allocation ranges. See [scope](../../../docs/performance/MEMORY.md).
* [Placement](layout.py) uses the original link and 64, 144, 256 and
  512 bytes of additional text before the kernel. It reuses the objects,
  pairs 20 new inputs across the ten links and covers all adverse primary
  times, past dev.5 losses and each middle-size systems case. The final
  study adds both outer sizes for two-worker sum and sort, spawn,
  buffered lines, two-thread atomics and child cancellation. These
  post-pilot diagnostics never override a primary decision.
  [Diagnostics](diagnose.py) retain stack reports, IR, linked assembly,
  time samples and repeated live-heap probes.
* [The replay](replay.py) removes counter setup, relinks all ten images,
  changes randomized order and uses 258 different seeds for the two
  profiles. It excludes the primary, preflight, placement and dev.5
  replay seeds. Some programs ignore the seed. It holds batch sizes
  fixed and takes 20 fresh rounds. This tests repeatability on the same
  machine. Independent hardware remains an open validation step.
* [Retention](retention.py) repeats full calls in one process, checking
  output every time and sampling after completed calls at powers of two.
  The normal image records smaps RSS, descriptor and thread counts and
  glibc arenas. A different image tracks allocation ownership. The fixed
  tracking table would contaminate RSS.

## Decision procedure

Each time or RSS median has a two-sided sign interval with at least 99%
marginal coverage under stationary independent sampling. For 30 rounds
use order statistics 8 and 23. For 20 use 4 and 17. The error bounds of
0.005223 and 0.002577 give at least 96.87% simultaneous coverage for
time and RSS of the candidate and the three controls in one primary
row by a union bound. This does not extend to the whole suite. OS
scheduling, thermals and correlated trials can violate the model.
Only successful, correct runs enter comparisons. The network study
keeps and penalizes incomplete workloads.

A win requires the candidate upper endpoint below **every** rival lower
endpoint. A loss requires its lower endpoint above at least one rival
upper endpoint. A tie requires identical singleton allocation ranges.
Overlap stays open. Missing measurements stay unavailable. Heap ranges
are empirical. A time win plus a lower or tied peak live heap qualifies as
`efficient`. For `bounded` the upper RSS bound must also be at most 64 KiB
above the lowest rival lower bound. That 16-page margin is explicit.
`joint` still requires strictly lower time, live heap and RSS. A separate, stricter RSS check called `resident` requires both faster
execution and strictly lower RSS irrespective of heap. The ratio
divides control time by candidate time. Positive deltas indicate extra
cost in the candidate. A primary win is called confirmed only when the
replay also separates in the same direction.

## Additional studies

* [Async execution](async/README.md) includes the Tokio scheduler,
  current-thread and multithreaded execution, a polling loop, ready
  queues, lifetime stress and readiness dispatch.
* [Synchronization and parallelism](sync/README.md) distinguishes direct
  runtime probes from the ordinary language and application cases.
* [Loopback](net/README.md) includes checked HTTP responses, file bodies,
  UDP datagrams, TCP records, limits on active requests, a separate
  generator CPU, idle sockets, partial I/O and recorded dropped arrivals.
* [Worker applications and SQLite](apps/README.md) include both complete
  process cost and request timings. The p99 budget applies to the
  open-loop generator. A closed-loop SQLite run cannot establish an
  equal-offer latency advantage.

## Validate and regenerate

[Validation](validate.sh) records each step and exit status in a new
`VALIDATION_DIR`. It expects prebuilt debug and release drivers, the local
`target/cross` Zig and QEMU sysroots, rust-std components in `target/v08`,
Wine and the local browser paths used on this machine. Adapt these paths
or run the listed commands individually. Use the independent stress
scripts in the three studies above as well. Do not time these jobs.

To check the archived samples and regenerate the reports in a copy of
this tree, run the following from the repository root.

```bash
set -euo pipefail
p=benchmarks/v09/dev6
(cd benchmarks/v09/results/linux-x64-dev6 && sha256sum --check --quiet SHA256SUMS.txt)
python3 "$p/scores.py"
python3 "$p/regressions.py"
python3 "$p/supplement.py"
NODE_PATH="$PWD/target/v08/browser/node_modules" BROWSER=/opt/helium-browser-bin/helium \
  node "$p/dashboard_test.cjs" benchmarks/v09/reports/linux-x64-dev6/index.html
```

For a fresh experiment, collect main and application outputs with
`python3 "$p/archive.py" collect --id "$id" --apps "applications-$id"`
in a separate copy of the lab. Install the additional study data using
their instructions before running the report commands. Preserve the
originals. The [validation summary](../results/linux-x64-dev6/validation.json)
and compressed logs include the editor extension host and the offline
dashboard as separate follow-ups.

## Package verification

After building all three drivers, the extension and the playground, run
these commands in the repository root.

```bash
python3 scripts/dist.py linux-x64 windows-x64 macos-arm64
python3 benchmarks/v09/dev6/check_dist.py
```

The second command checks the ZIPs, driver bytes, archived measurements,
handbook, VSIX and playground, then runs `bash scripts/test-dist.sh` in
a temporary Linux prefix. It writes
`target/dist/tep-0.9.0-dev.6-verification.json`. The Windows and macOS
checks establish package integrity. Native installation on those two
systems still needs to be tested.
