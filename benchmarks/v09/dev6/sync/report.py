"""Generate the checked synchronization ledger from archived JSON."""
from collections import Counter
from pathlib import Path
import gzip
import json
from statistics import median
import sys

SRC = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent
LANG = ("dev5", "dev6", "gcc", "clang", "rust")
OTHER = ("dev5", "gcc", "clang", "rust")


def read(file):
    data = (SRC / file).read_bytes()
    return json.loads(gzip.decompress(data) if file.endswith(".gz") else data)


def table(header):
    print("\n|" + header + "|")
    print("|---" + "|---:" * header.count("|") + "|")


def line(*cells):
    print("|" + "|".join(map(str, cells)) + "|")


def label(row):
    return row["name"].removeprefix("channel_"), row["n"], row["workers"]


def interval(row, lang):
    # Same per-median bounds as the central scoreboard.
    times = sorted(s[2] for s in row["samples"][lang])
    assert len(times) == 15
    return times[2], times[-3]


def sign(row, rival):
    lo, hi = interval(row, "dev6")
    a, b = interval(row, rival)
    return "+" if hi < a else "−" if lo > b else "?"


def reproduce(row, replay, rival):
    old, new = sign(row, rival), sign(replay, rival)
    return old if old == new else "?"


def primary(rows, replay):
    print("""# Parallel workers and channels on Linux x86-64

[Interpretation](../../../../docs/performance/CONCURRENCY.md) · [Method and raw files](../../dev6/sync/README.md)

## First layout and replication

Time in µs per full transfer or warm dispatch. M/s gives millions of
messages or elements per second for dev.6. P counts sender plus receiver
threads for channels and configured workers for parallel work.
The ratio column gives paired dev.5 time divided by dev.6 time in the
first layout with a pointwise 96.48% sign interval. The adjacent ratio
uses the second layout and a separate seed.

The last four signs compare dev.6 to dev.5, GCC, Clang and Rust in order.
A + or − requires separated 99.26% median intervals in the same direction
on **both** layouts. A ? covers overlap or a changed verdict. These
checks have no multiplicity correction across rows. This secondary test
requires replication in addition to the dashboard's first-layout test.""")
    table("Work|N|P|dev.5|dev.6|GCC|Clang|Rust|M/s|Ratio [low, high]|Replay|Signs")
    decisions = []
    for r in rows:
        q = replay[label(r)]
        assert r["params"] == q["params"] and r["affinity"] == q["affinity"]
        for study in (r, q):
            for samples in zip(*(study["samples"][k] for k in LANG), strict=True):
                assert len({s[0] for s in samples}) == 1
            for k in LANG:
                assert median(s[2] for s in study["samples"][k]) / r["reps"] == study["time_ns"][k]
        times = r["time_ns"]
        md, lo, hi = r["ratios"]["dev5"]
        signs = "".join(reproduce(r, q, k) for k in OTHER)
        decisions.append(signs)
        line(*label(r), *(f"{times[k]/1000:.2f}" for k in LANG),
             f"{1000*r['n']/times['dev6']:.2f}", f"{md:.2f} [{lo:.2f}, {hi:.2f}]",
             f"{q['ratios']['dev5'][0]:.2f}", "`" + signs + "`")
    table("Relative to|Faster on both|Slower on both|Unresolved")
    for i, name in enumerate(OTHER):
        results = Counter(d[i] for d in decisions)
        line(name, *(results[k] for k in "+−?"))
    all_three = Counter("+" if d[1:] == "+++" else "−" if "−" in d[1:] else "?" for d in decisions)
    line("All three controls", *(all_three[k] for k in "+−?"))


def costs(row, lang, base):
    """Bounds on lower-is-better costs. Fixed per-row factors cancel across rivals."""
    samples = row["samples"][lang]

    def bounds(values):
        xs = sorted(values)
        assert len(xs) == 15
        return (xs[2], xs[-3]) if min(xs) > 0 else None

    warm = bounds(s[2] / row["reps"] for s in samples)
    out = dict(time=warm, rss=bounds(s[7] for s in samples),
               cpu=bounds(s[4] for s in samples),
               memory=bounds(s[7] * sum(s[1:4]) for s in samples))
    name, n, p = label(row)
    if p > 1 and row["unit"] == "elements":
        reference = base.get((name, n // p if name == "weak" else n, 1))
        if reference:
            a, b = interval(reference, lang)
            factor = reference["reps"] * reference["n"] / n
            out["scaling"] = (factor * warm[0] / b, factor * warm[1] / a)
    return out


def verdict(cost, rivals, metric):
    if any(cost[k].get(metric) is None for k in ("dev6", *rivals)):
        return "missing"
    lo, hi = cost["dev6"][metric]
    a, b = (min(cost[k][metric][i] for k in rivals) for i in (0, 1))
    if hi < a:
        return "win"
    if lo > b:
        return "loss"
    if metric in ("heap", "traffic") and lo == hi == a == b:
        return "tie"
    return "open"


def composite(outcomes, heap_ties=False):
    if "missing" in outcomes:
        return "missing"
    if "loss" in outcomes:
        return "loss"
    if heap_ties and outcomes[1] == "tie":
        return outcomes[0]
    return "win" if set(outcomes) == {"win"} else "open"


def scoreboards(rows, replay):
    print("""
## Replicated timing and resource scoreboards

Cells count **wins / losses / ties / open / unavailable** relative to
the column. The last column requires beating all three controls. Timing,
RSS, efficiency and scaling require the same separated interval decision
on both layouts. Heap and cumulative traffic use the range of the three
separate census runs. A tie requires equal constant byte counts. Any
missing input makes a comparison unavailable. Combined rows count a loss
when any required metric has a replicated loss.

CPU and RSS efficiency use all completed operations over the entire
timed region, including startup and teardown. Scaling compares warm
throughput speedups relative to each implementation's own one-worker run
using opposite interval endpoints. It is reported only for multiworker
rows with a corresponding serial measurement. The strict joint row
requires lower time, peak live heap and high-water RSS separately.
All bounds are pointwise and include no multiple-comparison adjustment.""")
    metrics = dict(time="Warm time or complete transfer", rss="Peak RSS", heap="Peak live heap",
                   traffic="Cumulative requested bytes", efficient="Faster with equal or lower heap",
                   resident="Faster with lower RSS", joint="Strict joint", cpu="Throughput per core",
                   memory="Throughput per MiB", scaling="Parallel scaling")
    groups = [(k,) for k in OTHER] + [OTHER[1:]]
    scores = {k: [Counter() for _ in groups] for k in metrics}
    first = {label(r): r for r in rows}
    for key in first:
        panels = [{k: costs(layout[key], k, layout) for k in LANG} for layout in (first, replay)]
        census = {k: {} for k in LANG}
        for k, observations in replay[key]["heap"].items():
            assert len(observations) == 3
            if any(v["unknown_frees"] for v in observations):
                continue
            for metric, field in (("heap", "peak_live"), ("traffic", "bytes")):
                values = [v[field] for v in observations]
                census[k][metric] = min(values), max(values)
        for i, rivals in enumerate(groups):
            states = {m: verdict(census, rivals, m) for m in ("heap", "traffic")}
            for m in ("time", "rss", "cpu", "memory", "scaling"):
                a, b = [verdict(c, rivals, m) for c in panels]
                states[m] = "missing" if "missing" in (a, b) else a if a == b else "open"
            t, h, r = (states[k] for k in ("time", "heap", "rss"))
            states.update(efficient=composite([t, h], True), resident=composite([t, r]),
                          joint=composite([t, h, r]))
            for m, state in states.items():
                if m != "scaling" or state != "missing":
                    scores[m][i][state] += 1
    table("Metric|dev.5|GCC|Clang|Rust|Best control")
    for k, title in metrics.items():
        counts = [" / ".join(str(c[s]) for s in ("win", "loss", "tie", "open", "missing"))
                  for c in scores[k]]
        line(title, *counts)


def scaling(rows):
    print("""
## Scaling

Each cell gives speedup and parallel efficiency, calculated from warm
medians relative to one worker in the same implementation. Weak scaling
holds work per worker constant and uses aggregate throughput speedup.
The final column is dev.6 logical read plus write bandwidth in GB/s on
the streaming pass. These are descriptive ratios of separate trials.""")
    table("Work|N|P|dev.5|dev.6|GCC|Clang|Rust|GB/s")
    reference = {}
    for r in rows:
        name, n, p = label(r)
        key = name, n // p if name == "weak" else n
        if r["unit"] == "messages":
            continue
        if p == 1:
            reference[key] = r["time_ns"]
        if key not in reference:
            continue
        ratios = [reference[key][k] / r["time_ns"][k] * (p if name == "weak" else 1)
                  for k in LANG]
        line(name, n, p, *(f"{f:.2f}× {100*f/p:.0f}%" for f in ratios),
             f"{16*n/r['time_ns']['dev6']:.2f}" if name == "stream" else "—")


def resource(rows):
    print("""
## Whole workload costs for dev.6

Medians from each complete adapter invocation. Cold includes pool startup
and the first dispatch. End includes thread join and destruction. Channel
timing already covers the entire transfer. P95 interpolates the 15 batch
means per call. CPU cores and CPU efficiency include cold, warm and end
together. V and I count voluntary and involuntary context switches.
Efficiency is measured in millions of elements or messages per second
per CPU core or per MiB of process high-water RSS. RSS uses the entire
process, including setup and the input array.""")
    table("Work|N|P|Cold µs|End µs|P95 µs|CPU cores|V|I|RSS KiB|M/s/core|M/s/MiB")
    for r in rows:
        ss = r["samples"]["dev6"]
        t = sorted(s[2]/r["reps"]/1000 for s in ss)
        count = r["n"] * (r["reps"] + int(r["unit"] == "elements"))
        c = [s[4]*1000/sum(s[1:4]) for s in ss]
        per_cpu = [count/s[4] for s in ss if s[4] > 0]
        per_mem = [count*1000*1024/sum(s[1:4])/s[7] for s in ss if s[7] > 0]
        line(*label(r), *(f"{median(s[i] for s in ss)/1000:.2f}" if ss[0][i] else "—" for i in (1,3)),
             f"{.7*t[13]+.3*t[14]:.2f}", f"{median(c):.2f}",
             *(median(s[i] for s in ss) for i in (5, 6, 7)),
             *(f"{median(series):.2f}" if len(series) == 15 else "—" for series in (per_cpu, per_mem)))


def memory(rows, replay):
    print("""
## Linked allocation census

Range of peak requested live bytes over three checked executions per
layout-independent workload in a separate instrumented build. The last
four columns give dev.6 allocation calls, cumulative requests, post-run
live bytes and maximum allocator slack in bytes. Shared library internals,
thread stacks and pre-existing objects are outside this tracker.
Channels in C keep the header on the stack. The common input contributes
8N bytes to every parallel implementation. A dash indicates an unmatched
free or missing coverage. Instrumented runs have separate scheduling.""")
    table("Work|N|P|dev.5|dev.6|GCC|Clang|Rust|Calls|Bytes|Retained|Slack")
    for r in rows:
        mem = replay[label(r)]["heap"]

        def span(k, field):
            if any(s["unknown_frees"] for s in mem[k]):
                return "—"
            values = [s[field] for s in mem[k]]
            return min(values) if min(values) == max(values) else f"{min(values)}–{max(values)}"

        line(*label(r), *(span(k, "peak_live") for k in LANG),
             *(span("dev6", k) for k in ("allocations", "bytes", "retained_live", "slack")))


def profile(rows):
    observations = read("counters.json.gz")
    print("""
## Why dispatch costs changed

Independent diagnostic binaries on up to four physical performance cores.
Each cell gives dev.5 / dev.6 medians over five complete process bodies.
Perf events include worker user space through inheritance. A dash means
unavailable, unscheduled or multiplexed observations. Lock, signal,
broadcast and wait calls count direct pthread entries in a separate
build. These counts depend on interleaving. The raw trials include C
adapters and the Rust hardware counters.""")
    table("Work|N|P|Locks|Signals|Broadcasts|Waits|Cycles|Instructions|Branch misses|Cache misses")
    for entry in sorted(observations["rows"], key=lambda d: tuple(d["params"])):
        params = entry["params"]
        row = next(r for r in rows if r["params"] == params)

        def cell(metric, i):
            out = []
            for k in ("dev5", "dev6"):
                values = [s[i] for s in entry[metric][k]]
                out.append(str(median(values)) if metric == "locks" or min(values) > 0 else "—")
            return " / ".join(out)

        line(*label(row), *(cell(metric, i) for metric in ("locks", "perf") for i in range(4)))


def storage():
    print("""
## Two-worker persistent thread pool

Each process submits 1,024 batches of 1,024 tasks and consumes every
result. Idle CPU covers a 100 ms pause following a 10 ms settling period.
The sampled glibc footprint uses allocated arena bytes plus direct
mappings and includes allocator caches. Baseline and dropped measurements
both include the caller's handle buffer. Semaphore timing covers 500,000
uncontended acquire and permit drop pairs after thread shutdown.""")
    data = read("storage.json")
    table("Metric|dev.5|dev.6")
    for i, k in enumerate(data["trial_keys"].split()):
        if i:
            line(k, *(median(s[lang][i] for s in data["trials"]) for lang in LANG[:2]))
    table("Size in bytes|dev.5|dev.6")
    for i, k in enumerate(data["layout_keys"].split()):
        line(k, *(data["layout"][lang][i] for lang in LANG[:2]))


def ordinary():
    print("""
## Ordinary tep commands

Whole-process times include input construction, four-worker pool startup,
processing, checksum, printing and shutdown. The 95% bootstrap intervals
describe the ratio of the two medians. All 15 interleaved pairs have
matching stdout after two warmups.""")
    table("Command|dev.5 ms|dev.6 ms|Ratio|95% interval")
    for mode, name in enumerate(["Chunks 8192 × 16", "Map 65536 × 4",
                                 "Dense sort 8192 × 32", "Wide sort 65536 × 4"]):
        data = read(f"ordinary-{mode}.json")
        assert data["outputs_match"]
        lo, hi = data["speedup_ci95"]
        line(name, *(f"{data[k]['median_s']*1000:.3f}" for k in ("baseline", "candidate")),
             f"{data['speedup_median']:.2f}", f"{lo:.2f}–{hi:.2f}")


def diagnosis():
    if (SRC / "participation.json.gz").exists():
        print("""
## Two-worker participation before callback lowering

First matrix executables, 21 randomized pairs. Tracing was performed
separately. Active is the mean number of distinct threads that executed
a nonempty chunk per call. Caller is its mean chunk count out of eight.
Times are µs per call. The paired dev.5 / earlier dev.6 interval has
97.34% pointwise coverage.""")
        table("Profile|N|Allowed CPUs|dev.5|Earlier dev.6|Active before / after|Caller before / after|Interval")
        for row in read("participation.json.gz")["rows"]:
            a, b = (row["entries"][lang] for lang in ("dev5", "tep"))

            def mean_count(info, fn):
                return sum(fn(c) for c in info["counts"]) / len(info["counts"])

            ratios = sorted(m[0]/n[0] for m, n in zip(a["samples"], b["samples"], strict=True))
            line(row["profile"], row["n"], len(row["cpus"]),
                 *(f"{median(s[0] for s in info['samples'])/1000:.2f}" for info in (a, b)),
                 *(" / ".join(f"{mean_count(info, fn):.2f}" for info in (a, b))
                   for fn in (lambda c: sum(x > 0 for x in c), lambda c: c[0])),
                 f"{ratios[5]:.3f}–{ratios[-6]:.3f}")

    if (SRC / "callback-trial.json.gz").exists():
        print("""
## Isolated direct callback experiment

Unchanged sum-of-squares algorithm and configured pool size. All times
are µs per kernel invocation. The earlier dev.6 binary uses an indirect
function call. Direct is the isolated stateless callback candidate.
The final column is the paired ratio of earlier / direct times with
96.48% pointwise sign bounds. This trial guided the final compiler edit.""")
        table("Profile|N|P|dev.5|Earlier|Direct|GCC|Clang|Rust|Ratio [low, high]")
        data = read("callback-trial.json.gz")
        for row in data["rows"]:
            samples = row["samples"]
            times = {}
            for k, ss in samples.items():
                assert len(ss) == 15
                times[k] = median(s[0] for s in ss) / (1000 * data["reps"])
            ratio = sorted(a[0]/b[0] for a, b in zip(samples["tep"], samples["direct"], strict=True))
            line(row["profile"], row["n"], row["p"],
                 *(f"{times[k]:.2f}" for k in ("dev5", "tep", "direct", "gcc", "clang", "rust")),
                 f"{ratio[7]:.2f} [{ratio[3]:.2f}, {ratio[11]:.2f}]")

    if (SRC / "ordinary-replay.json").exists():
        print("""
## CLI replay with the final compiler

Both executable hashes matched the first CLI trial. Interleaved
whole-process trials again checked stdout after two warmups.""")
        table("Mode|dev.5 ms|dev.6 ms|Ratio|95% interval")
        for mode, data in enumerate(read("ordinary-replay.json")["rows"]):
            assert data["outputs_match"]
            lo, hi = data["speedup_ci95"]
            line(mode, *(f"{data[k]['median_s']*1000:.3f}" for k in ("baseline", "candidate")),
                 f"{data['speedup_median']:.2f}", f"{lo:.2f}–{hi:.2f}")


def availability():
    if not (SRC / "availability.json").exists():
        return
    data = read("availability.json")
    print("""
## Empty and full channel probes

Median ns per unsuccessful nonblocking attempt on a connected 64-word
ring. Each sample contains 131,072 checked operations on one CPU.
No other client competes for the lock. Fifteen randomized rounds,
with the same paired sign interval as the first-layout trials. These
diagnostics are separate from the replicated throughput study.""")
    table("Operation|dev.5|dev.6|GCC|Clang|Rust|Paired ratio [low, high]")
    assert data["trials"] == 15 and data["n"] == 131072 and data["capacity"] == 64
    for mode, name in (("empty", "Empty receive"), ("full", "Full send")):
        rows = [r for r in data["samples"] if r["mode"] == mode]
        assert [r["trial"] for r in rows] == list(range(15))
        times = [median(r["ns"][k] for r in rows) / data["n"] for k in LANG]
        ratios = sorted(r["ns"]["dev5"] / r["ns"]["dev6"] for r in rows)
        line(name, *(f"{t:.2f}" for t in times),
             f"{ratios[7]:.2f} [{ratios[3]:.2f}, {ratios[11]:.2f}]")


def main():
    rows = sorted(read("raw.json.gz")["rows"], key=lambda r: (r["name"], *label(r)[1:]))
    replay = {label(r): r for r in read("replay.json.gz")["rows"]}
    assert len(replay) == len(rows)
    primary(rows, replay)
    scoreboards(rows, replay)
    scaling(rows)
    resource(rows)
    memory(rows, replay)
    availability()
    profile(rows)
    storage()
    ordinary()
    diagnosis()


if __name__ == "__main__":
    main()
