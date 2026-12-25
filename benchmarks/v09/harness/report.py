#!/usr/bin/env python3
"""Publish immutable raw trials, CSV, workload decisions and an offline dashboard."""
import argparse
from collections import Counter
import csv
import gzip
import json
from pathlib import Path
from statistics import median
import sys

from build import HERE, ROOT, SUITE
from measure import compare, stats

LANGS = ("tep08", "tep", "clang", "gcc", "rust")
CATEGORIES = dict(A="Idiomatic", B="Matched", C="Optimized", D="Applications",
                  E="Deployment", F="Toolchain")
RIVALS = ("C", "Rust", "best", "previous")
DECISIONS = ("tep", "C", "Rust", "inconclusive", "unavailable")


def read_runs(paths):
    for path in paths:
        raw = path.read_bytes()
        if raw.startswith(b"\x1f\x8b"):
            raw = gzip.decompress(raw)
        content = json.loads(raw)
        yield from content if isinstance(content, list) else [content]


def compact(row, sample, build):
    fields = dict(trials=len(sample["ns"]), **stats(sample["ns"]))
    fields["low"], fields["high"] = fields.pop("ci99") or [None, None]
    for key in ("binary_bytes", "stripped_bytes", "staticlib_bytes", "build_ns",
                "allocations", "allocated_bytes", "reps", "perf_status"):
        fields[key] = sample.get(key, build.get(key))
    fields["needed"] = " ".join(sample["needed"]) if "needed" in sample else None
    for key in ("peak_kib", "wall_ns", "cold_ns", "startup_ns", "setup_ns"):
        values = sample.get(key)
        fields[key] = median(values) if values else None
    if not fields["peak_kib"]:
        fields["peak_kib"] = None
    for p in ("p50", "p95", "p99"):
        fields["event_" + p] = sample.get("latency_ns", {}).get(p)
    counts = sample.get("counters", [])
    fields["counter_samples"] = len(counts)
    for i, name in enumerate(("cycles", "instructions", "branch_misses", "cache_misses")):
        fields[name] = median(x[i] for x in counts) if counts else None
    fields["ipc"] = median(x[1] / x[0] for x in counts if x[0]) if fields["cycles"] else None
    # Eight observed transfers in each complete call, excluding initialization traffic.
    passes = {"memory_copy": 16, "memory_fill": 8}.get(row["name"])
    fields["logical_GB_s"] = row["n"] * passes / fields["median"] if passes else None
    return fields


def summarize(runs):
    rows = []
    seen = set()
    for run in runs:
        key = run["metadata"]["args"]["id"]
        if key in seen:
            raise ValueError(f"duplicate run id {key}")
        seen.add(key)
        for row in run["rows"]:
            result = {k: row[k] for k in ("group", "category", "profile", "name", "n")}
            result["run"] = key
            result["results"] = {}
            samples = row["results"]
            for lang, sample in samples.items():
                if not sample["ns"] or min(sample["ns"]) <= 0:
                    raise ValueError(f"invalid duration in {key} {row['name']}")
                build = run["builds"].get(f"{row['profile']}/{row['group']}/{lang}", {})
                fields = compact(row, sample, build)
                result["results"][lang] = fields
                sample["stats"] = stats(sample["ns"])
            c = ["clang"] if row["name"].startswith("wasm_") else ["gcc", "clang"]
            result["comparisons"] = {rival: compare(samples, names) for rival, names in
                                      (("C", c), ("Rust", ["rust"]), ("best", [*c, "rust"]),
                                       ("previous", ["tep08"]))}
            flags = []
            if result["comparisons"]["previous"]["decision"] == "tep08":
                flags.append("time")
            if "tep08" in samples and "tep" in samples:
                now, old = (result["results"][k] for k in ("tep", "tep08"))
                for field, threshold in (("stripped_bytes", 1.05), ("allocations", 1.0),
                                         ("allocated_bytes", 1.05)):
                    if (now[field] is not None and old[field] is not None and
                            now[field] > threshold * old[field]):
                        flags.append(field)
            result["flags"] = flags
            rows.append(result)
    if not rows:
        raise ValueError("no measurements")
    return rows


def records(rows):
    for row in rows:
        for impl, fields in row["results"].items():
            record = {k: row[k] for k in ("run", "profile", "category", "group", "name", "n")}
            record.update(implementation=impl, **fields, flags=" ".join(row["flags"]))
            for label, comp in row["comparisons"].items():
                for key in ("decision", "fastest", "ratio"):
                    record[f"{label}_{key}"] = comp.get(key)
                record[f"{label}_low"], record[f"{label}_high"] = comp.get("interval", (None, None))
            yield record


def fmt(comp):
    if "ratio" not in comp:
        return "—"
    bounds = " [%.3f, %.3f]" % tuple(comp["interval"]) if "interval" in comp else ""
    return f"{comp['ratio']:.3f}×{bounds} {comp['decision']}"


def markdown(rows, name):
    yield f"# tep performance measurements · {name}"
    yield (f"[Offline dashboard](index.html) · [CSV](../../results/{name}/measurements.csv) · "
           f"[Raw JSON (gzip)](../../results/{name}/raw.json.gz) · "
           "[Methods](../../../../docs/performance/METHODOLOGY.md)")
    yield ("Each row is a separate workload and size. Times are medians in µs per call, command "
           "or service request. A ratio above one favors current tep. Brackets bound the ratio "
           "of population medians with at least 95% coverage per row under independent sampling. "
           "Decisions use unrounded values. A dash denotes unavailable comparisons. "
           "C uses the faster compiler, with Clang alone on Wasm. "
           "When competitors win, the language is the fastest observed median. "
           "Intervals do not distinguish tied competitors from each other.")
    yield "## Regression review"
    flagged = [r for r in rows if r["flags"]]
    yield (f"{sum('time' in r['flags'] for r in rows)} slower rows versus 0.8. "
           "Also flagged are any additional directly observed allocations or more than "
           "5% growth in requested bytes or stripped size. Size and allocation flags are "
           "individual observations. A shared executable can flag several rows.")
    if flagged:
        yield "|Run|Profile|Class|Workload|N|0.8 / current|Review|\n|---|---|---|---|---:|---|---|"
        for r in flagged:
            yield (f"|{r['run']}|{r['profile']}|{r['category']}|{r['name']}|{r['n']}|"
                   f"{fmt(r['comparisons']['previous'])}|{', '.join(r['flags'])}|")
    yield "## Comparisons by run and category"
    yield ("|Run|Build|Class|Rival|tep wins|C wins|Rust wins|0.8 wins|Inconclusive|Unavailable|\n"
           "|---|---|---|---|---:|---:|---:|---:|---:|---:|")
    for run, profile, cat in dict.fromkeys((r["run"], r["profile"], r["category"]) for r in rows):
        subset = [r for r in rows if (r["run"], r["profile"], r["category"]) == (run, profile, cat)]
        for label in RIVALS:
            counts = Counter(r["comparisons"][label]["decision"] for r in subset)
            cells = [run, profile, cat, label] + [str(counts[k]) for k in
                    ("tep", "C", "Rust", "tep08", "inconclusive", "unavailable")]
            yield "|" + "|".join(cells) + "|"
    for key in dict.fromkeys((r["run"], r["profile"], r["category"]) for r in rows):
        subset = [r for r in rows if (r["run"], r["profile"], r["category"]) == key]
        run, profile, category = key
        yield f"## {run} · {profile} · {category} {CATEGORIES[category]}"
        counts = Counter(r["comparisons"]["best"]["decision"] for r in subset)
        yield " · ".join(f"{d} {counts[d]}" for d in DECISIONS)
        yield ("|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|\n"
               "|---|---:|---:|---:|---:|---:|---:|---|---|---|---|")
        for r in subset:
            cells = [r["name"], str(r["n"])]
            cells.extend(f"{r['results'][k]['median']/1000:.4f}" if k in r["results"] else "—"
                         for k in LANGS)
            cells.extend(fmt(r["comparisons"][k]) for k in RIVALS)
            yield "|" + "|".join(cells) + "|"


def history(path):
    """Read the original interleaved checkpoint samples, keeping blocks separate."""
    if not path:
        return []
    archive = json.loads(gzip.decompress(path.read_bytes()))
    trials = []
    stages = {"tep": "0.8", "pass1": "1 · Local ranges", "pass2": "2 · Liveness",
              "kernels08": "0.8", "kernels3": "3 · Push", "kernels4": "4 · Hash probe",
              "kernels5": "5 · UTF-8", "kernels6": "6 · Rejected", "kernels7": "7 · Rejected",
              "kernels8": "8 · Append", "kernels9": "9 · Decimal"}
    for block in ["ownership", *(f"step{i}" for i in range(3, 10))]:
        for r in archive["logs/" + block]["rows"]:
            series = {stages[stage]: stats(v["ns"]) for stage, v in r["results"].items()}
            trials.append(dict(block=block, name=r["name"], n=r["n"], series=series))
    return trials


def publish(runs, out, name, progression=None):
    rows = summarize(runs)
    results, reports = (out / d / name for d in ("results", "reports"))
    if results.exists() or reports.exists():
        raise FileExistsError("use a new report id to preserve previous measurements")
    template = (HERE / "dashboard.html").read_text()
    stages = json.dumps(history(progression), separators=(",", ":")).replace("<", "\\u003c")
    template = template.replace("__STAGES__", stages)
    reports.mkdir(parents=True)
    results.mkdir(parents=True)
    raw = json.dumps(runs, separators=(",", ":")).replace(str(ROOT), "$ROOT")
    (results / "raw.json.gz").write_bytes(gzip.compress(raw.encode(), mtime=0))
    with (results / "measurements.csv").open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=next(records(rows)), lineterminator="\n")
        writer.writeheader()
        writer.writerows(records(rows))
    with (reports / "REPORT.md").open("w") as file:
        table = False
        for line in markdown(rows, name):
            if not table or not line.startswith("|"):
                file.write("\n" if file.tell() else "")
            print(line, file=file)
            table = line.startswith("|")
    payload = json.dumps(rows, separators=(",", ":")).replace("<", "\\u003c")
    (reports / "index.html").write_text(template.replace("__DATA__", payload))
    print(f"{len(rows)} rows in {reports}")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, default=SUITE)
    parser.add_argument("--id", required=True)
    parser.add_argument("--progression", type=Path, help="optional dev.1 progression.json.gz")
    parser.add_argument("--fail-on-regression", action="store_true")
    args = parser.parse_args()
    if not args.id or not all(x.isalnum() or x in "_-" for x in args.id):
        parser.error("use letters, digits, underscore or hyphen for --id")
    rows = publish(list(read_runs(args.raw)), args.out, args.id, args.progression)
    if args.fail_on_regression and any(r["flags"] for r in rows):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
