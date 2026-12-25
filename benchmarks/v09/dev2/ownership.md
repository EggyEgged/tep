# Ownership and cleanup experiments

[Isolated trials](../results/linux-x64-dev2/ownership.json.gz) ·
[Summary](../results/linux-x64-dev2/ownership.csv) ·
[Exploratory samples and profiles](../results/linux-x64-dev2/ownership-passes.json.gz)

The controlled experiment builds the same Rust probe twice against
`dc2dc0a`. The second build replaces only `borrowck/` and `cleanup.rs`.
Both use release optimization with incremental Rust compilation and
cross-crate LTO disabled to make the individual passes quick to rebuild.
Use the main release comparison for the shipping compiler and historical
7.01 ms ownership measurement. Mixing that time into these ratios would
conflate code changes and build profiles.

## Final isolated measurements

The 20 randomized pairs per case used CPU 4 on the Linux x86-64
i5-13420H reference machine. The 600 observations include one timed
phase per fresh process. The 79 exact oracle comparisons included 54
successful programs, 18 E0410 conflicts and seven E0401 move errors.
All matched, including warning and diagnostic spans. The targeted
release suites passed all 25 ownership, 21 interpreter oracle and ten
concurrency tests in the isolated source.

| Workload | Before ms | After ms | Speedup | Ratio interval | Median process peak KiB, before → after |
|---|---:|---:|---:|---:|---:|
| 256 records | 2.550 | 0.224 | 11.39× | 10.94–11.77 | 20,828 → 13,004 |
| 512 records | 5.360 | 0.454 | 11.81× | 11.23–12.31 | 21,364 → 14,424 |
| 1,024 records | 11.076 | 0.928 | 11.93× | 11.27–12.48 | 28,796 → 18,614 |
| 1,024 + live loan | 14.648 | 4.081 | 3.59× | 3.50–3.70 | 28,776 → 18,546 |
| 64 simultaneous loans | 7.346 | 3.042 | 2.41× | 2.32–2.47 | 20,448 → 12,688 |
| 128 nested reborrow chains | 2.650 | 1.244 | 2.13× | 2.04–2.18 | 20,952 → 12,884 |
| 64 partial repairs | 1.716 | 0.501 | 3.43× | 3.31–3.54 | 20,806 → 12,876 |
| 128 branch diamonds | 58.664 | 0.294 | 199.57× | 196.79–203.58 | 70,406 → 12,912 |
| 16 nested scopes | 0.424 | 0.013 | 33.77× | 32.85–34.36 | 20,424 → 12,482 |
| Nested loops | 0.132 | 0.054 | 2.43× | 2.37–2.54 | 20,368 → 12,618 |
| Borrowed generics | 0.067 | 0.040 | 1.66× | 1.61–1.71 | 20,526 → 12,614 |
| Nested regions | 0.084 | 0.045 | 1.87× | 1.80–1.93 | 20,428 → 12,640 |
| Async main | 0.214 | 0.054 | 3.94× | 3.74–4.08 | 20,584 → 12,486 |
| Cleanup of 512 values | 89.512 | 0.361 | 248.16× | 244.13–258.31 | 20,968 → 17,458 |
| Full rejected loop check | 64.188 | 32.709 | 1.96× | 1.93–2.00 | 20,614 → 12,736 |

The 385-block graph used 82% less peak memory across the complete
probe process. The large ratio there measures a very specific graph
with many initially missing locals. Loops and unreachable predecessors
retain states for longer. The 1,024-record recheck still takes about
12 times the partial scan budget below and costs 4.4 times as much with
one loan spanning the whole function. Persistent analysis across edits
remains separate work.

## Why the checker was expensive

The 1,024-record input generates 6,149 MIR locals, 15,369 instructions
and one block. A sequential scan of the 144-byte instruction records
would read 2.21 MB, about 75 µs at the dev.1 machine's measured streaming
rate of 29.55 GB/s. This is a partial budget. It leaves out locals,
dynamic projections, dataflow and cache behavior.

A SIGPROF sample of the original release probe contained 3,083 instruction
pointers across setup and 390 ownership passes. Destroying live snapshots
and inserting move paths each accounted for 192 exclusive samples.
Cloning live subtrees accounted for 157, type cloning for 155 and
`World::has_ref` for 143. Another 641 were unresolved. The isolated
controls below show the cost of each intervention.

| Archive key | Change and workload | Previous → new median, ms |
|---|---|---:|
| dense | Direct whole-local moves, ordered partial paths, 1,024 records | 11.003 → 8.013 |
| refs | Memoize reference containment per body and avoid empty backward analysis | 8.290 → 2.213 |
| direct | Borrow local types and avoid allocating direct targets with no live aliases | 2.214 → 1.056 |
| deltamix | Record reversible liveness changes on 1,024 records with a live reference | 10.160 → 6.033 |
| aliasmix | Borrow the already closed live map and use direct targets for 64 simultaneous mutable loans | 5.512 → 3.030 |
| settledcfg | Release final acyclic entries for 256 branch diamonds, 769 blocks | 53.110 → 3.752 |
| slotscfg | Represent trailing empty origin slots implicitly, same 769 blocks | 3.895 → 0.867 |
| rangesdrops | Restrict cleanup to the ordered subtree, 512 values with destructors | 97.914 → 1.063 |
| flatdrops | Store leaves contiguously with local offsets | 1.071 → 0.550 |
| rootsdrops | Reuse the proof that a flagged field needs destruction | 0.551 → 0.373 |

Each row compares measurements from its own block. The preliminary
wide probes had three processes per build with eight timed calls each,
the mixed runs two with five calls each, the CFG ladder one with three
calls and the cleanup ladder two with four calls. Each process warmed
up once. The CFG ladder measured whole-probe peak RSS of 110,216 KiB
before acyclic reclamation and 13,992 KiB after it at 769 blocks.
Treat these as exploratory. The raw keys ending in `prof` are independent
SIGPROF runs. Bare names hold timings in ns, `mix` and `drops` group
timings by workload, and `cfg` holds [peak KiB, times in ns]. The initial
histogram uses the existing ThinLTO probe.

The loan-free case alone was misleading. After the first three passes
the live-reference case still took 10.28 ms and the 64-loan case changed
only from 7.46 to 7.33 ms in the exploratory run. Sparse changes and
borrowing a closed map address both. Of 996 samples after the latter
change, 646 were still in live-map and origin-set iterators on 64 loans.
An inverse index of owners to active loans would have to preserve the
transitive reborrow graph and ordered conflict witnesses. On the large
acyclic graph, state merging remained visible after removing empty
origin clones. Dense missing-slot merges still cost linear time per join.

Cleanup showed a separate quadratic problem. At 64, 128, 256 and 512
destructor values it took 1.42, 5.49, 22.17 and 95.96 ms in the initial
ladder. At 512, 2,259 of 3,867 samples were in the flag iterator alone.
After the ordered-range fix, B-tree range traversal and search still
appeared prominently. The final flat representation visits leaves in
the same local and field order as the async flag map.

## Correctness conditions

- The dense root is consulted before its sorted descendants. Joins retain
  both, including conflicting whole and partial moves. Reinitializing a
  field splits a missing ancestor before clearing the written subtree.
- The immutable local types determine which whole values can hold origins.
  A projected write conservatively marks its root as a potential carrier.
  Vector pushes carrying references additionally retain vector roots.
  Only when no origin can exist is the backward query empty. Forward
  ownership, initialization, permission and lifetime checks still run.
- Backward iteration retains all liveness keys through convergence. It
  checks the same exit spans and successor order. The trace restores each
  previous span or absence in reverse update order. Each forward revisit
  starts from its own block entry. Indirect authority, depth limits and
  transitive loans still go through the original checks.
- An entry is consumed only after every incoming edge has delivered a
  final update. An unreachable predecessor can therefore retain an entry
  longer. It never blocks processing. Every cycle keeps a pending edge
  and uses ordinary union and requeue logic. The original loop budget
  and FIFO witness order are unchanged.
- Cleanup assigns IDs by depth-first visitation of fields in declaration
  order. Only a leaf and its ancestors have established drop requirements.
  A place outside that range still uses the full projected type query.

## Reproduction

Run on Linux from the repository root with the Rust dependencies cached.
The temporary source is a Git archive. Neither working tree is rewritten.
Choose a free performance core instead of CPU 4 if required. The runner
locks each pair of processes. Avoid independent builds during measurement.

```bash
set -euo pipefail
mkdir -p target/dev2
d=$(mktemp -d "$PWD/target/dev2/ownership.XXXXXXXX")
mkdir "$d/src"
git archive dc2dc0a | tar -x -C "$d/src"
crate=compiler/tep_compiler
mkdir -p "$d/src/$crate/examples"
cp benchmarks/v09/dev2/ownership.rs "$d/src/$crate/examples/"
for revision in base final; do
    if [ "$revision" = final ]; then
        cp "$crate"/src/borrowck/*.rs "$d/src/$crate/src/borrowck/"
        cp "$crate/src/cleanup.rs" "$d/src/$crate/src/"
    fi
    (cd "$d/src" && CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_INCREMENTAL=true \
        cargo build --release --locked --offline -p tep_compiler --example ownership)
    cp "$d/src/target/release/examples/ownership" "$d/$revision"
done
gcc -O2 benchmarks/v09/harness/launch.c -o "$d/launch"
taskset -c 4 python3 benchmarks/v09/dev2/ownership.py --before "$d/base" \
    --after "$d/final" --launcher "$d/launch" --out "$d/results"
```

Each positive trial checks the source, selects main and re-verifies its
typed body. For bodies with drops the probe strips only the inserted
flag and destroy instructions, resets the count and asserts that
re-elaboration reproduces the complete debug representation. The
cleanup case times re-elaboration on a cloned body. The rejection case
times a complete semantic check through the E0410 error. Setup, input
cloning, result destruction and debug formatting stay outside the phase.
The raw process times and peak RSS include all that work. The program
never executes the generated functions.

The seed is 926115. The runner compares the ordered MIR and warnings or
full diagnostic representations including spans before timing, with a
separate known-outcome oracle for generated moves, repairs and reborrows.
The final runs shuffle workloads and each version pair. Each observation
uses a fresh process, one warmup and one timed call. The reported ratios
divide before by after. The ratio interval combines 99% marginal sign
intervals for each median. Coverage is at least 98% per comparison under
independent observations, without correction across workloads.
