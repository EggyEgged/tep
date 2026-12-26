# Synchronization and parallel workloads

[Findings and safety argument](../../../../docs/performance/CONCURRENCY.md) · [All observations](../../reports/linux-x64-dev6/SYNC.md)

## Reproduction

The performance probes target Linux x86-64 with pthreads, glibc, procfs
and sysfs. Use the [frozen reference](../../README.md) at
`target/dev6/base`, both release drivers, Clang and LLVM including
`opt` and `ld.lld`, GCC, Python 3.11+, Cargo and the two crates in
[Cargo.lock](Cargo.lock). Crossbeam is a benchmark-only dependency.
Builds use its offline cache. The sample host had twelve logical CPUs.
On larger hosts restrict affinity to 64 or fewer CPUs before measurement.
For the storage, CLI and two-worker diagnostic, adapt CPU IDs 0, 2, 4
and 6 to four physical cores on the local host. The CLI helper uses
`BENCH_COMPARE` or the optimize skill's default installation path.

Run these commands at the repository root in a fresh work directory.
Measurements share the dev.6 advisory lock. Keep other compilation,
sanitizers and unrelated workloads idle while measuring. The participation
diagnostic uses the two profiles from the *first* matrix build. The
final compiler retains stateless callback targets, so reproducing the
intermediate diagnostics requires both first and final systems builds.
Skip the participation and callback trial commands for a final-only
checkout. Their published samples remain available. The
[first-build patch](../../results/linux-x64-dev6/before-callbacks/restore.patch)
captures the two source differences from the release build.

```sh
set -eu
d=benchmarks/v09/dev6/sync
p=target/dev6/sync
python3 "$d/model.py"
"$d/check.sh"
"$d/build.sh"
"$d/ordinary.sh"
python3 "$d/oracle.py"
python3 "$d/run.py"
python3 "$d/replay.py"
python3 "$d/counters.py"
python3 "$d/storage.py"
python3 "$d/availability.py"
# Optional intermediate comparisons with both matrix builds available.
python3 "$d/participation.py"
python3 "$d/callback_trial.py"
python3 "$d/report.py" "$p" > "$p/SYNC.md"
```

To regenerate the report from published files, run
`python3 benchmarks/v09/dev6/sync/report.py` without a directory argument.
The historical 516 comparisons are a separate study. The dashboard
uses the first-layout supplemental trials. This report also requires
replication before marking a direction in its timing table.

## What runs

[probe.c](probe.c) links unchanged into all five implementations.
[adapter.c](adapter.c) selects either the compiled runtime ABI or a
pthread control. [control.rs](control.rs) uses scoped Rust threads and
Crossbeam Channel 0.5.17. The two tep runtimes are built from the frozen
and candidate trees as separate objects. This isolates dispatch costs.
[ordinary.tep](ordinary.tep) exercises the compiler, standard library,
runtime and complete process together. The main application suite also
includes independent tep, C and Rust implementations.

Each row has 15 rounds. Within a round every implementation gets the same
seed and a randomly chosen launch position. The order of rows is also
randomized. Fresh processes may share warm filesystem pages. CPU affinity
prefers separate physical cores, then siblings, with the entire allowed
set used for the last parallel configuration. Scheduling within the CPU
set is up to Linux. Every nonzero exit, 30 second timeout, unexpected
result width or checksum mismatch aborts the run.

* Channels use one blocking send and receive per message. Each worker
  owns a fixed share of the total count. Widths are 1 and 64 words of
  8 bytes. Each word equals the message sequence number plus seed.
  Receivers compare the first and final words, sum the first words
  and the common driver checks the arithmetic progression. The skew case
  gives half the work to the first of four senders. The other three
  split the remainder. The channel timer includes creation, worker
  startup, the transfer, join and teardown. Tep and Rust share endpoint
  references through the call. C has no independently droppable handles.
  Disconnect, ordering and destructor coverage lives in the stress tests.
* Parallel invocations create a pool, perform one cold dispatch, time
  several repeated dispatches and destroy the pool. C and Rust partition
  an equal set of chunk indices statically across P−1 workers and the
  caller, synchronizing at both ends. Tep creates P workers. The caller
  can help run work in both tep versions. A dev.6 top-level dispatch
  permits at most P simultaneous chunk callbacks. dev.5 could use P+1.
  All versions get the same P logical CPUs in this study. The one-worker
  case runs serially, retaining the same callback contract.
* The shared transform adds seven to each 64-bit element and optionally
  applies 16 rounds of unsigned shift, XOR and multiplication. It always
  writes the result in place. A positional checksum after all dispatches
  prevents a dead result. Compute rows use roughly 4P chunks. Weak
  scaling uses 32,768 elements per worker. Streaming uses 4,194,304
  elements in chunks of 131,072. The tiny case calls the callback once
  per element. Both of the latter rows use zero multiply rounds.
  The reported streaming traffic assumes a logical read and write of
  8 bytes per element. No DRAM bus counter is implied.

## Audit files

* [raw.json.gz](raw.json.gz) records compiler versions, binary hashes
  and sizes, CPU lists, row parameters, launch order and samples.
  Channel parameters are kind, N, producers, consumers, capacity, skew,
  width. Capacity −1 is unbounded. Other parameters are kind, N, P,
  chunk size, rounds of arithmetic, repetitions and width. The driver
  adds the zero-based trial index to the row seed. Each sample holds
  checksum, cold ns, warm ns, teardown ns, user plus system µs,
  voluntary switches, involuntary switches and high-water RSS KiB.
  Channel cold and teardown fields are zero because the complete
  operation is in the warm field.
* [replay.json.gz](replay.json.gz) repeats all rows with seed 395169
  and shuffled text sections via LLD seed 457. A second, untimed
  executable links the [heap census](../../dev4/heap.c) and checks
  three invocations per row against the corresponding replay checksum.
  Requested heap excludes allocator metadata, stacks and shared-library
  allocations. Unknown frees make a comparison unavailable. The RSS
  observer reads VmHWM directly from each original process.
* [counters.json.gz](counters.json.gz) records separate diagnostic
  samples on up to four physical cores. Linux perf events inherit to
  workers. The observer rejects multiplexed events and records failed
  opens as negative errno values. Another binary counts calls to
  pthread primitives. These wrappers cannot see internal libc entries,
  system calls or Rust's own synchronization paths.
* [storage.json](storage.json) records nine pairs with a two-worker
  ThreadPool and a maximum of 1,024 live task handles at a time.
  The caller submits and joins 1,048,576 tasks per process. Footprints
  use glibc `mallinfo2` and are snapshots at fixed points.
* [availability.json](availability.json) isolates failed nonblocking
  operations on an empty or full ring of 64 words. Each process creates
  and joins a thread before testing, then runs on one CPU with both
  endpoints connected. The [C](availability.c) and
  [Rust](examples/availability.rs) programs check every failure, the
  returned send payload, FIFO contents on drain and successful reuse.
  This measures the immediate return path, excluding contention,
  parking and wakeups. Each sample is elapsed ns for 131,072 attempts.
  List and mapping order preserve the randomized launch order.
  This diagnostic is separate from the 44 replicated throughput rows.
* [participation.json.gz](participation.json.gz) contains the two-worker
  diagnostic. Relinked callback tracing counts each lane's chunks, caller
  first. Timings use the untouched executables under both CPU budgets.
  The order of pairs follows Python random.Random(23987).
* [callback-trial.json.gz](callback-trial.json.gz) compares the early
  dev.6 build (the tep key) with an isolated compiler retaining the
  typed callback target (direct). The helper name and its explanatory
  comment changed before landing. Each timing sample records elapsed
  ns for four invocations, the first-call ns and the driver thread's
  hardware counters, or a counter failure indicator. Both executable
  generations are needed for a new comparison. The script expects
  the earlier matrix under `target/dev6/main` and the final matrix
  under `target/dev6/final` and uses the final direct-call executable
  in a rerun. The release scoreboard uses the full final matrix.
* [Final CLI replay](ordinary-replay.json) checks outputs and records
  matching executable hashes for the two CLI builds and the linked C
  runtime probes before and after the callback edit.
* [Ordinary CLI data](ordinary-0.json) through [mode 3](ordinary-3.json)
  contain summary statistics and digest checks from the skill helper.
  Its wait4 RSS can inherit the launcher's footprint on Linux and is
  excluded from resource comparisons. [pilots.json.gz](pilots.json.gz)
  contains exploration samples from intermediate local binaries. Their
  hashes identify the development stages. They used the native systems
  driver at 4N with input seed 79 and 13 rounds, the first discarded.
  Concurrent builds, unrecorded random launch order and changing sources
  make these unsuitable as release evidence.

## Verifying the callback comparison

The systems IR in the isolated compiler trial and the final release
build had SHA-256 digest
`b43cda63bc7bc0adcf62eb160921ca72244c0ada0c080838a9b49b9e9ce1c8bb`.
The linked files differed only by the IR filename in the ELF string
table, `devirt.ll` in the trial and `kernel.ll` in the release.
Extracting the `.text` sections with `objcopy --dump-section` gave the
following SHA-256 hashes in both builds.

| Profile | Code section |
|---|---|
| Portable | `ff5d0f59e0381c4dca3f195aa8c6dbd08d283747bd6e63c35ff0a0f3a422d399` |
| Native | `89ad1e1de4a4dac5a72250c1e06dd7c325a3bf1492e4049651e17c1a225b51fb` |

The original trial's executable hashes can be checked directly from
the final build by normalizing that one filename in memory.

```sh
python3 - <<'PY'
from pathlib import Path
import gzip, hashlib, json
trial = json.load(gzip.open('benchmarks/v09/dev6/sync/callback-trial.json.gz'))
for profile, hashes in trial['hashes'].items():
    image = Path(f'target/dev6/final/{profile}-systems/tep/bench').read_bytes()
    assert image.count(b'kernel.ll') == 1
    assert hashlib.sha256(image.replace(b'kernel.ll', b'devirt.ll')).hexdigest() == hashes['direct']
PY
```

## Interpretation

For 15 paired ratios the fourth and twelfth observations bound the
population median with 96.48% sign coverage under independent stationary
trials. The signs in the ledger use the stricter third and thirteenth
observations of each separate timing distribution, giving 99.26%
coverage per median. A direction requires separated intervals on both
layouts. Coverage is pointwise. Drift, hybrid core scheduling and
multiple rows limit inference. The CLI helper uses bootstrap intervals
on ratios of medians. Neither the historical scoreboard nor the
strict combined victory rule changes.

P95 describes a distribution of 15 batch means. Individual message
latency and queue residence cannot be inferred from these means.
A 99.9th percentile of 15 observations would primarily describe the
slowest process. Use the dedicated application and scheduler probes
for service-level latency. This small study also cannot establish
steady-state fairness or starvation freedom from observed throughput.
