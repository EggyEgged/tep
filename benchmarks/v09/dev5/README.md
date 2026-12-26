# Algorithm and library laboratory · 0.9.0-dev.5

[Study](../../../docs/performance/DEV5.md) · [Offline dashboard](../reports/linux-x64-dev5/index.html) · [All rows](../reports/linux-x64-dev5/REPORT.md) · [Regression ledger](../reports/linux-x64-dev5/REGRESSIONS.md) · [Trials](../results/linux-x64-dev5/raw.json.gz) · [Validation](../results/linux-x64-dev5/validation.json)

## Preserve the references

The original HEAD was `2e1633dd36b6ed99931d8aa15a8a0d12d259fee0`.
The working tree already contained dev.4. The local, read-only
`target/dev5/base` includes that uncommitted source, non-ignored new
files, both compiler builds, the runtime, libraries and previous
distributions. `target/dev5/base.sha256` has SHA-256
`25151b97cef4d4a8b79d1b90cda1cab7a7542128d61ede6d31b21c7e3fc222b6`.
The original release compiler has SHA-256
`59837bb6114bff34e101a29a9138f0652785918e9d30d5f7e2f0bf3697eb7bbf`.
Check the [complete local manifest](../results/linux-x64-dev5/dev4-original.sha256.gz)
when those binaries are available.

For a fresh checkout, first follow [rebuild isolated controls](../dev3/README.md#rebuild-isolated-controls)
for 0.8, dev.1 and dev.2, then the first [dev.4 lab](../dev4/README.md#reference-and-reproduction)
command block for dev.3. The following restores the dev.4 **source** from
the original commit plus its [overlay](../results/linux-x64-dev5/dev4-overlay.tar.gz).
The source manifest was tested in a separate tree. Paths, build snapshots
and toolchain changes can change a rebuilt binary's digest.
Skip these commands when `target/dev5/base` already exists.

```bash
set -eo pipefail
d=target/dev5
base=$d/base
archive=$PWD/benchmarks/v09/results/linux-x64-dev5
mkdir -p "$d"
mkdir "$base"
git archive 2e1633dd36b6ed99931d8aa15a8a0d12d259fee0 | tar -x -C "$base"
tar -xzf "$archive/dev4-overlay.tar.gz" -C "$base"
(cd "$base" && gzip -dc "$archive/dev4-sources.sha256.gz" | sha256sum --check --quiet -)
cargo build --locked -p tep --release --manifest-path "$base/Cargo.toml" --target-dir "$d/ref-build"
mkdir -p "$base/target/release"
cp "$d/ref-build/release/tep" "$base/target/release/tep"
(cd "$base" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum >../base.sha256)
chmod -R a-w "$base" "$d/base.sha256"
```

## Run from the repository root

Use x86-64 Linux with glibc, Rust 2024, Clang and LLVM including opt,
GCC, Python 3.11+, SQLite, binutils, Node and the [application dependencies](../README.md).
This host has an Intel i5-13420H, Clang 23.1.7, GCC 16.2.1, rustc 1.100.1
and binutils 2.47. Adjust affinity lists and the allocator path for another
machine. Use a fresh ID. Keep compilation jobs and other benchmarks idle
through measurement. The lab programs share an advisory lock.

```bash
set -eu
p=benchmarks/v09/dev5
d=target/dev5
id=repeat
cargo build --workspace --locked
cargo build --release --locked -p tep
cargo test --workspace --locked
cargo test --workspace --release --locked
python3 -m unittest discover -s "$p"
python3 "$p/check_heap.py"
python3 "$p/format_oracle.py"
python3 "$p/format_differential.py"
python3 "$p/apps_oracle.py"
python3 tests/runtime/fast_text.py
python3 tests/runtime/text_differential.py --base "$d/base/target/release/tep"
target/release/tep run --release tests/runtime/typed_limits.tep
bash scripts/sanitize.sh
python3 scripts/concurrency.py --tsan
python3 benchmarks/v09/harness/sanitize.py --fuzz 4
mkdir "$d/loop-$id"
ln -s "$PWD/$d/base/target/release/tep" "$d/loop-$id/tep"
ln -s "$PWD/$d/base/runtime" "$d/loop-$id/runtime"
python3 benchmarks/v09/dev3/loops.py --snapshot "$d/loop-$id"
BASELINE="$d/base/target/release/tep" bash benchmarks/v09/dev3/check_modes.sh
python3 benchmarks/v09/dev3/check_targets.py --tep target/release/tep
python3 benchmarks/v09/harness/phases.py "$d/base" "$d/old-$id"
python3 benchmarks/v09/harness/phases.py . "$d/new-$id"

python3 "$p/matrix.py" controls --id "$id"
python3 "$p/matrix.py" time --id "$id" --cpus 4 0 2 6 --trials 30 --batch-ms .5
python3 "$p/matrix.py" memory --id "$id"
python3 "$p/supplement.py" apps --id "$id"
python3 "$p/supplement.py" cache --id "$id"
python3 "$p/collections_sort.py" --out "$PWD/$d/$id/collections.json.gz"
python3 benchmarks/v09/dev3/latency.py --baseline "$d/base/target/release/tep" \
  --baseline-probe "$d/old-$id/target/release/probe" \
  --candidate-probe "$d/new-$id/target/release/probe" --trials 30 \
  --helper "$HOME/.codex/skills/optimize/scripts/bench_compare.py" --out "$d/$id/latency.json.gz"
python3 "$p/layout.py" --id "$id"
python3 "$p/sensitivity.py" --id "$id" --tcmalloc /usr/lib/libtcmalloc_minimal.so.4
python3 "$p/diagnose.py" --id "$id"
python3 "$p/replay.py" --id "$id"
python3 "$p/matched.py" --id "$id"
python3 "$p/app_profile.py" --id "$id"
python3 "$p/line_probe.py" --id "$id"
python3 "$p/ownership.py" --id "$id" --baseline-probe "$d/old-$id/target/release/probe" \
  --candidate-probe "$d/new-$id/target/release/probe"
```

The optional optimize helper adds an independent build-and-run comparison.
The latency harness retains its old positional names. In the archived file
`dev2` selects the frozen dev.4 driver and `dev3` selects dev.5. Check
their digests under `sha256`. The old probe here came from the dev.4
study. Also follow the [project validation guide](../../../docs/project/validation.md)
for application, cross-target, editor and distribution checks.

## Rebuild the reports

The timing lab stores executable hashes, IR, disassembly, object files,
commands and trial data in `target/dev5/<id>`. The smaller publication
archive lives in `benchmarks/v09/results/linux-x64-dev5`. To publish a
different run, use a separate copy of the checkout. Copy the compressed
JSON files from the run directory and rename each
`extra-{apps,cache}/raw.json.gz` to `apps.json.gz` or `cache.json.gz`.
Keep pilot results separate. Regenerate the tables and test offline
navigation using Playwright Core and a local Chromium executable.

```bash
p=benchmarks/v09/dev5
python3 "$p/scores.py"
python3 "$p/regressions.py"
python3 "$p/additional.py"
BROWSER=/path/to/chromium node "$p/dashboard_test.cjs" benchmarks/v09/reports/linux-x64-dev5/index.html
```

## Decision rules

The 86 contracts, Python models, observers and normal optimization
flags are unchanged. Each revision uses its own release compiler, embedded
library and hosted runtime. LLVM opt verifies the IR and Clang compiles it at O3.
C builds use GCC and Clang at O3. All three disable FP contraction. Rust
uses opt-level 3, one codegen unit and abort-on-panic. Native adds host CPU
tuning. Keep generation, initialization, cleanup and checksum consumption
inside the original measurement boundary.

* Nine implementations, two profiles and twelve inputs per kernel give
  18,576 oracle checks. Two driver calls precede each timed batch.
  The first call is also timed separately. Two short calibration batches
  choose at least one repetition, aiming for 0.5 ms. The input seed is
  913. Seed 90317 shuffles the implementations within each of 30 rounds.
  Each process is fresh. Kernel p95 and p99 interpolate per-call batch
  means. They have limited precision and do not estimate request tails.
* Hardware counters bracket the clock interval on the calling thread.
  They omit kernel, child and worker activity. Only complete scheduled
  groups enter the counter medians. The [held-out replay](replay.py)
  removes counter setup, relinks the same kernel objects, retains the
  primary batch sizes and changes both seed and shuffle order. It uses
  20 more rounds per implementation. The 258 seeds exclude the primary,
  preflight, placement and allocator seeds. Some kernels ignore seeds.
* RSS uses 20 further fresh processes per implementation, seed 90318,
  two warmups and one measured call. Heap uses separate linked probes
  and three one-call observations. [Memory accounting](../../../docs/performance/MEMORY.md)
  describes returned libc storage, stack, arena, copies and scope limits.
  Logical copy rate counts eight reads and eight writes of N bytes.
  Fill counts eight writes. Timing still includes initialization.
* The median interval is the 8th through 23rd of 30 samples, or the
  4th through 17th of 20. The independent, stationary sign model gives
  two-sided error at most 0.005223 and 0.002577 respectively. The
  union bound gives at least 95.29% coverage for nine time medians and
  96.87% for time and RSS across dev.5 and the three controls in one
  row. No suite-wide guarantee applies. Heap ranges are empirical.
* Compare the upper endpoint to the minimum lower endpoint across
  controls. Reverse the endpoints for a loss. Equal endpoints leave
  time and RSS open. Only the same singleton observed allocation range
  earns a tie. Missing metrics stay unavailable. Ratios divide rival
  time by dev.5 time. Positive deltas mean more time or space for dev.5.
* **Efficient** requires a time win with a lower or tied peak live heap.
  **Bounded** also requires the upper dev.5 RSS endpoint to be no more
  than 64 KiB above the rival lower endpoint. This predeclared 16-page
  tolerance on this host admits small page differences. **Joint** retains
  the strict rule requiring lower time, heap and RSS. An established
  disadvantage defeats a composite criterion. Missing data take priority.

## Additional experiments

* [Placement](layout.py) varies the input each round across the original
  link and 64, 144, 256 and 512 bytes of padding. Each block interleaves
  both versions and all five layouts. It covers every separated slowdown
  against dev.4, the earlier dev.4 regressions and selected 2N controls.
  [Matched placement](matched.py) checks the adverse families again with
  selected sections in the same order at offsets 0, 16, 32 and 48 from
  a page boundary. Run `python3 benchmarks/v09/dev5/matched.py --id repeat`.
  It verifies symbol locations and records unrelocated section digests.
  These are diagnostic layouts with unchanged compiled objects.
* [Sensitivity](sensitivity.py) changes the core and then the allocator
  for selected portable workloads on 24 varied inputs. The optional
  TCMalloc library must be supplied locally. [Profiles](diagnose.py)
  use SIGPROF separately on unchanged links. The archive also includes
  emitted IR, linked disassembly and static frame reports for both profiles.
* [Application trials](supplement.py) compare each revision's own package
  with the same input and output checks. The external controls are the
  original optimized C and Rust programs. In each profile the four
  programs run at scales 1, 4, 16 and 64, with JSON capped at 24 instead
  of 64 to respect its document limits. Shuffle applications and versions
  in each round. Exclude two startup warmups, keep 20 fresh process times,
  then run 20 separate RSS observations. Three startup rows run separately.
  The cache uses 1,024 slots and uniform or concentrated replacements,
  including complete allocation, writes, publication and destruction.
  Heap probes span 1, 8 and 32 cache lifetimes per process.
* [Sorting](collections_sort.py) uses eight distributions × three sizes,
  20 shuffled seeded trials, a Python checksum and separate direct
  allocation counts. Both C builds get the adaptive algorithm in the
  same translation unit. Rust uses its own standard sort. Each archived
  sample begins with batch ns, first-call ns and optional hardware events.
  Divide the first field by `reps` for a per-call time. The main suite
  retains its historical contracts and algorithms.
* The files ending in `-pilots.json.gz` and `collections-bulk.json.gz`
  describe development experiments. Some intermediate variants were
  removed and some ran during other work. See the [algorithm notes](../../../docs/performance/ALGORITHMS.md)
  for the intermediate measurements, remaining costs and rejected changes.

## Follow-up checks

[Matched placement](matched.py), [application profiling](app_profile.py)
and [ownership repeats](ownership.py) are diagnostic. The application
probe uses the native linked IR and the corresponding hosted object.
Its larger static census table is excluded from timing and RSS. The
[discarded line reader](line_probe.py) consumes the same native calc IR
and needs the census object from the application profile. Its error
oracle intentionally checks that input consumption **differs**. The
rejected reader exists only in that script.

The [archive checksums](../results/linux-x64-dev5/SHA256SUMS.txt) cover
the data, original overlay and logs. Check from the results directory
with `sha256sum --check SHA256SUMS.txt`. The three local release ZIPs
have independent checksum files in `target/dist`. Run
`bash scripts/test-dist.sh` after packaging on Linux.
