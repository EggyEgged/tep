#!/usr/bin/env python3
"""Render the dev.2 offline lab from recorded samples, without invoking compilers."""
import argparse
import csv
import gzip
import json
from pathlib import Path
from statistics import median
import sys
from collections import defaultdict
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
SUITE = HERE.parent
sys.path.insert(0, str(SUITE / "harness"))
from measure import stats

LABELS = {"tep08": "0.8", "tep1": "dev.1", "tep": "dev.2", "make": "Make", "cargo": "Cargo",
          "clang": "Clang", "gcc": "GCC", "rustc": "rustc"}
RIVALS = ("gcc", "clang", "rustc", "make", "cargo")
TARGETS = {("records", "check", 1024): 10, ("records", "ownership", 1024): 2,
           ("hello", "unchanged", 1): 5, ("arithmetic", "private", 1): 30,
           ("editor", "diagnostic", 0): 10, ("repl", "expression", 1): 5,
           ("hello", "clean_dev", 1): 40}
BLOCKS = ("history", "hello", "arithmetic", "graphs", "types", "scale", "appsbench",
          "apppkg", "larger", "big", "sessions", "scaling", "profile", "oracle", "census")


def read(path):
    if path.suffix == ".gz":
        return json.loads(gzip.decompress(path.read_bytes()))
    return json.loads(path.read_bytes())


def write_raw(path, content):
    encoded = json.dumps(content, separators=(",", ":"), allow_nan=False).encode()
    path.write_bytes(gzip.compress(encoded, mtime=0))


def comparison(rows, choices):
    competitors = [k for k in choices if k in rows]
    if not competitors or "tep" not in rows:
        return None
    fastest = min(competitors, key=lambda k: rows[k]["median"])
    current = rows["tep"]
    res = dict(against=fastest, ratio=rows[fastest]["median"] / current["median"], status="exploratory")
    if min(rows[k]["trials"] for k in [*competitors, "tep"]) >= 20:
        lo = min(rows[k]["lo"] for k in competitors) / current["hi"]
        hi = min(rows[k]["hi"] for k in competitors) / current["lo"]
        res.update(lo=lo, hi=hi, status="faster" if lo > 1 else "slower" if hi < 1 else "inconclusive")
    return res


def summarize(r):
    s = stats(r["ns"])
    lo, hi = s.pop("ci99") or (None, None)
    s.update(lo=lo, hi=hi, trials=len(r["ns"]))
    for k in ("cpu_ns", "peak_kib", "resident_kib", "binary_bytes", "exit_ns"):
        s[k] = median(r[k]) if r.get(k) else None
    s["source_bytes"] = r.get("source_bytes")
    s["lines"] = r.get("lines")
    # An unchanged receipt, startup or execution is not a source-processing throughput test.
    s["bytes_s"] = (s["source_bytes"] * 1e9 / s["median"] if s["source_bytes"] and
                    r["metric"] in ("check", "clean_release", "clean_dev", "object",
                                    "project_dev", "project_release") else None)
    return s


def group(raw):
    grouped = {}
    for block, dataset in raw.items():
        if block in ("oracle", "census", "session_trace", "worker_trace"):
            continue
        for row in dataset if isinstance(dataset, list) else dataset["rows"]:
            w, m, n, b = [row[k] for k in ("workload", "metric", "n", "boundary")]
            k = (w, m, n, b)
            g = grouped.setdefault(k, dict(case=w, metric=m, n=n, boundary=b,
                                           target=TARGETS.get((w, m, n)) if b != "workers" else None,
                                           series={}))
            if row["compiler"] in g["series"]:
                raise ValueError(f"duplicate sample {k}")
            g["series"][row["compiler"]] = summarize(row)
    for g in grouped.values():
        if g["boundary"] == "workers":
            # These identify worker limits for a single compiler.
            g["series"] = dict(sorted(g["series"].items(), key=lambda pair:
                                      int(pair[0]) if pair[0].isdigit() else 100))
        g["history"] = comparison(g["series"], ["tep1"])
        g["rival"] = comparison(g["series"], RIVALS)
    return list(grouped.values())


def profiles(raw):
    result = {}
    blocks = raw.get("profile", {}).get("profiles", {}).copy()
    for key, observation in raw.get("session_trace", {}).get("profiles", {}).items():
        blocks[f"modules_{key}"] = [observation]
    for key, observation in raw.get("worker_trace", {}).items():
        blocks[f"workers_{key}"] = [observation]
    for workload, samples in blocks.items():
        phases = [s["calls_and_inclusive_ns"] for s in samples]
        counts = [s["counters"] for s in samples]
        timers = {k: [median(p.get(k, [0, 0])[i] for p in phases) for i in range(2)]
                  for k in sorted(set().union(*phases))}
        if "external_ns" in samples[0]:
            timers["fork through exit"] = [1, median(s["external_ns"] for s in samples)]
            timers["outside main"] = [1, median(s["external_ns"] - s["calls_and_inclusive_ns"]["main"][1]
                                                for s in samples)]
        result[workload] = dict(timers=timers, counts={k: median(p.get(k, 0) for p in counts)
                                                       for k in sorted(set().union(*counts))})
    return result


def census(raw):
    observed = defaultdict(list)
    for obs in raw.get("census", {}).get("observations", []):
        for kind in ["hardware", "syscalls"]:
            for task, measures in (obs.get(kind) or {}).items():
                for k, value in (measures or {}).items():
                    if isinstance(value, (float, int)):
                        observed[task, obs["compiler"], k].append(value)
    result = {}
    for (task, compiler, k), values in observed.items():
        result.setdefault(task, {}).setdefault(compiler, {})[k] = median(values)
    return result


def fmt(c):
    if not c:
        return "—"
    interval = f' [{c["lo"]:.2f}, {c["hi"]:.2f}]' if "lo" in c else ""
    return f'{c["ratio"]:.2f}×{interval} {c["status"]}'


def export(raw, dest, report):
    for d in (dest, report):
        d.mkdir(exist_ok=True, parents=True)
    data = dict(groups=group(raw), traces=profiles(raw), resources=census(raw))
    rows = data["groups"]
    with (dest / "measurements.csv").open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        columns = list(next(iter(rows[0]["series"].values())))
        writer.writerow(["boundary", "workload", "metric", "n", "compiler", *columns])
        for g in rows:
            for lang, s in g["series"].items():
                writer.writerow([g["boundary"], g["case"], g["metric"], g["n"], lang,
                                 *[s[k] for k in columns]])
    results = "../../results/" + quote(dest.name, safe="")
    text = [
        "# Compiler measurements · 0.9.0-dev.2", "",
        "[Interactive report](index.html) · [Interpretation](../../../../docs/performance/DEV2.md) · "
        f"[CSV]({results}/measurements.csv) · [Raw observations]({results}/raw.json.gz)",
        "", "## How to read the measurements", "",
        "All durations below are medians in ms. Ratios divide the comparison time by the dev.2 time. "
        "For 20 or more trials the brackets divide opposite ends of distribution-free 99% median intervals. "
        "The fastest available external comparator is selected separately for each boundary. Its interval "
        "accounts for all measured competitors, including uncertainty about which is fastest. "
        "A range spanning 1 is inconclusive. Smaller trials are exploratory. "
        "Coverage applies per comparison, with no correction across workloads.", "",
        "The driver interval measures a version query. Direct runs use fresh processes and output paths. "
        "Project runs include package or Make overhead. The edit rows keep prior outputs and apply changes "
        "in sequence. The history rows use direct release builds of a single file. "
        "Editor and REPL rows time one response in an initialized session. "
        "Phase rows exclude process launch and teardown. A run row times the built executable through exit. "
        "RSS in the CSV is the largest individual process peak observed by wait4. "
        "Session resident_kib is measured after a successful repair or expression. "
        "Time fields in the CSV are nanoseconds. Source throughput uses bytes per second.", "",
        "N counts records, queries, instances, imported modules or packages, or dependent arithmetic operations. "
        "Editor N counts preceding statements. The zero row is a small document. Declarations N counts the "
        "operations in functions loaded by the REPL. The worker series shows the configured limit, with all "
        "eight physical cores available. See [the session and scaling protocols](../../dev2/README.md).", "",
        "C checks include name and type analysis. Rust emits metadata. The languages differ in safety "
        "guarantees, runtime and debug information. Missing cells represent unsupported or unmeasured boundaries. "
        "See [the contracts](../../dev2/competition.md) for flags and checksum requirements.", ""]
    for b in dict.fromkeys(g["boundary"] for g in rows):
        chunk = [g for g in rows if g["boundary"] == b]
        names = list(dict.fromkeys(k for g in chunk for k in g["series"]))
        names = sorted(names, key=lambda k: list(LABELS).index(k) if k in LABELS else
                       10 + (int(k) if k.isnumeric() else 20))
        header = ["Workload", "Metric", "N", "Trials", *[LABELS.get(k, k) for k in names],
                  "vs dev.1", "vs fastest external"]
        text.extend([f"## {b.capitalize()}", "", "| " + " | ".join(header) + " |",
                     "|" + "---|" * len(header)])
        for g in chunk:
            series, rival = g["series"], g["rival"]
            entry = [g["case"], g["metric"], str(g["n"]), str(min(s["trials"] for s in series.values())),
                     *[f'{series[k]["median"]/1e6:.4f}' if k in series else "—" for k in names],
                     fmt(g["history"]), (LABELS[rival["against"]] + " " if rival else "") + fmt(rival)]
            text.append("| " + " | ".join(entry) + " |")
        text.append("")
    text.extend(["## Trace and resource observations", "",
                 "The dashboard includes inclusive phase medians, per-session reuse counters, system calls, "
                 "hardware events and sampled process-tree RSS. Trace and counter runs are separate from "
                 "the primary timing experiments. A missing event is unavailable. Nested spans and simultaneous "
                 "resident pages can double-count work or shared memory.", ""])
    (report / "REPORT.md").write_text("\n".join(text))
    template = (HERE / "dashboard.html").read_text().replace("{{RESULTS}}", results)
    encoded = json.dumps(data, separators=(",", ":"), allow_nan=False).replace("<", "\\u003c")
    (report / "index.html").write_text(template.replace("/*DATA*/", encoded))
    print(len(rows), "groups", sum(len(g["series"]) for g in rows), "series")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--inputs", type=Path, help="collect a fresh set of measurements from this directory")
    cli.add_argument("--output", default="linux-x64-dev2")
    args = cli.parse_args()
    if not args.output or args.output in (".", "..", "linux-x64-dev1") or Path(args.output).name != args.output:
        cli.error("choose a dev.2 report folder name")
    dest, report = (SUITE / d / args.output for d in ["results", "reports"])
    source = dest / "raw.json.gz"
    if args.inputs:
        if source.exists():
            cli.error("use a fresh --output name to preserve previous results")
        raw = {k: read(args.inputs / (k + ".json")) for k in BLOCKS}
        for key, file in [("session_trace", "session-trace.json.gz"), ("worker_trace", "worker-trace.json")]:
            if (args.inputs / file).exists():
                raw[key] = read(args.inputs / file)
        dest.mkdir(exist_ok=True, parents=True)
        write_raw(source, raw)
    export(read(source), dest, report)
