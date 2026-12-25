# Additional native studies

[Main study](README.md) · [Applications and modes](../reports/linux-x64-dev3/SUPPLEMENT.md) · [CSV](../results/linux-x64-dev3/supplement.csv) · [Trials](../results/linux-x64-dev3/supplement.json.gz) · [Interpretation](../../../docs/performance/DEV3.md)

Use the same host and compiler setup as the main study. Run the scripts
from the project root with unused output names. The numerical CPU IDs
refer to the reference machine. Avoid concurrent builds, tests or other
timers. Every study with timed execution takes `target/v09/.timing`.

## Confirmation and code generation

After preparing `local-controls` and running `local-native` as described in
the [main protocol](README.md), use these commands.

```bash
lab=benchmarks/v09/dev3
runs=target/v09/runs
out=target/dev3/studies
mkdir -p "$out"
python3 "$lab/loops.py" --candidate target/release/tep
python3 "$lab/check_targets.py" --tep target/release/tep
python3 "$lab/driver.py" "$runs/local-controls" "$runs/local-native" "$out/driver" --tep target/release/tep
python3 "$lab/gaps.py" benchmarks/v09/results/linux-x64-dev3/measurements.csv > "$out/WORKLOADS.md"
python3 "$lab/placements.py" "$runs/local-controls" "$runs/local-native" "$out/placements"
python3 "$lab/codegen.py" "$runs/local-controls" "$runs/local-native" "$out/codegen"
python3 "$lab/reduction/run.py" "$out/reduction" --controls local-controls --main local-native
```

- [Loop oracle](../results/linux-x64-dev3/loops.json) checks successes,
  first failures and the sequence of allocation requests with controlled
  failures. [Driver repeat](../results/linux-x64-dev3/loops-driver.json)
  uses the distribution compiler. [Ownership](removal/README.md) has separate datasets.
- [Host objects](../results/linux-x64-dev3/driver.json.gz) compare each
  exported IR file byte for byte. The script compiles six direct release
  objects, verifies DWARF and requires a line table, links the original
  observer and runtime, and runs the same eight fixed lengths and four random lengths with varied seeds.
  It interleaves 60 rounds at a 2 ms batch target on eight base-size cases
  in each profile with the exported build, dev.2, GCC, Clang and Rust.
  The [earlier driver patch](../results/linux-x64-dev3/ir-driver.patch.gz)
  restores the measured IR driver from the distribution source. Apply it
  only in a separate copy. Both patches start from the distribution tree.
- [Relocations](../results/linux-x64-dev3/placements.json.gz) relink
  unchanged compute objects with zero, 64, 144, 256 and 512 bytes of
  inert text before the kernel. Verify five actual symbol addresses.
  Each profile has seven workloads, five toolchains, five layouts and
  60 rounds with varying seeds, for 21,000 timed processes. Compare the
  sign across placements before accepting a small difference.
- [Code generation](../results/linux-x64-dev3/codegen.json.gz) writes
  portable assembly, optimized IR where applicable, vectorizer remarks,
  a separate hardware event group and an llvm-mca scheduler model.
  Keep the unoptimized input in the sweep's `tep/kernel.ll`. The iterator
  relocation study compares five layouts of each tep version per profile.
  The [first study](../results/linux-x64-dev3/codegen-first.json.gz)
  preserves the earlier adverse case.
- [Widened sums](../results/linux-x64-dev3/reduction.json.gz) run a
  matched scalar source through five toolchains. A C driver prepares
  identical initialized i32 values, checks an independent i64 sum, warms
  twice, times only calls and consumes the accumulated result. Each
  complete absolute sum fits in 2⁵⁵. The driver varies offsets modulo
  64 B while respecting element alignment. Each short size has 60
  rounds and the 64 MiB case has 20. Float checks compare bit patterns
  except for NaN payloads. They include overlapping shared views.

To rebuild the intermediate experiment, apply
[`first.patch.gz`](../results/linux-x64-dev3/first.patch.gz) to a
**separate copy of the dev.3 source**. The patch converts final to first,
and excludes tests and documentation. Never apply it to the baseline.
Build that copy with `cargo build --locked -p tep --release`, then run

```bash
python3 "$lab/sweep.py" --id local-first --controls local-controls \
  --tep "$FIRST_TREE/target/release/tep" --trials 60 --batch-ms 0.5 --cpus 4 0 2 6
python3 "$lab/text_layout.py" "$runs/local-controls" "$runs/local-first" \
  "$runs/local-native" "$out/text"
python3 "$lab/text_layout.py" --regressions "$runs/local-controls" "$runs/local-first" \
  "$runs/local-native" "$out/regressions"
```

[Text layouts](../results/linux-x64-dev3/text-layout.json.gz) contain
3,600 trials on identical fragment sequences across three compiler
revisions. The [regression study](../results/linux-x64-dev3/regressions.json.gz)
adds 9,000 fresh processes. It checks fixed inputs on hash set, hash map,
CSV round trip and Option/Result and varies the seed on a second hash set
run. The [development log](../results/linux-x64-dev3/progression.json.gz)
keeps exploratory measurements from transient builds, including several
rejected variants. Some early stages were edited in place. Their raw
samples remain available but the intermediate compiler sources cannot
all be reconstructed from the archive. Reproduce the accepted composite
with the main study.

## Separate optimization and application runs

The original five-way harness gives all languages the same option to
optimize the kernel, leaving the observer outside LTO. It compiles
verified tep IR using Clang. For full LTO it uses the native compiler
linker plugin or LLD, and Rust fat LTO. For PGO it trains at seed 211
and evaluates at seed 913. See the [driver modes](../../../docs/performance/MODES.md)
for the separate end-user CLI and ThinLTO correctness checks.

```bash
run=benchmarks/v09/harness/run.py
common=(--cpus 4 0 2 6 --fuzz 4 --batch-ms 2)
python3 "$run" --id local-tuning "${common[@]}" --trials 60 --groups compute \
  --profiles portable o2 lto pgo --sizes 1 --cases vector_add dot_product \
  integer_reduction matrix_multiply matrix_transposed heapsort binary_search
python3 "$run" --id local-deploy "${common[@]}" --trials 60 --groups deployment
python3 "$run" --id local-apps "${common[@]}" --trials 20 --groups apps --profiles portable native
python3 "$lab/supplement.py" --out "$out" "$runs"/local-{tuning,deploy,apps}/raw.json
```

The archived tuning and deployment rows used the first dev.3 driver.
All four tuning profiles had byte-for-byte identical compute IR to the
final build. The deployment study is exploratory. Application data was
remeasured with the final driver. The [initial runs](../results/linux-x64-dev3/supplement-first.json.gz)
also retain the older applications. [Intermediate applications](../results/linux-x64-dev3/applications-ir-driver.json.gz)
preserve the IR study driver run. All supplemental categories use the
original protocol. They have a different comparator set, trial budget
and interval policy, and never contribute to the 516 main decisions.
`mtproc` and `taskapi` lack matched C and Rust programs. The browser
comparison uses Clang C and Rust where available.

Regenerate the supplemental tables directly with

```bash
python3 benchmarks/v09/dev3/supplement.py --out target/dev3/replay \
  benchmarks/v09/results/linux-x64-dev3/supplement.json.gz
```
