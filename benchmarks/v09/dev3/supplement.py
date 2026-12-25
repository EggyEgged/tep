"""Export applications and optional modes separately from the 516 kernel decisions."""
import argparse
import csv
import gzip
import json
from math import comb
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
from build import ROOT
from report import markdown, read_runs, records, summarize


def fastest_modes(runs):
    """Bound the minimum across profiles separately for each implementation."""
    profiles = ("portable", "o2", "lto", "pgo")
    labels = ("tep", "gcc", "clang", "rust")
    grouped = {}
    for run in runs:
        for row in run["rows"]:
            if row["group"] != "compute" or row["profile"] not in profiles:
                continue
            key = row["name"], row["n"], row["seed"], row["checksum"]
            group = grouped.setdefault(key, {})
            if row["profile"] in group:
                raise ValueError(f"duplicate profile for {key}")
            group[row["profile"]] = row["results"]
    if not grouped:
        return
    yield "## Best observed portable settings"
    yield ""
    yield ("Each compiler can choose its lowest median among O3 (portable), O2, full LTO "
           "and PGO. Times are in µs. For each workload, sign intervals cover all 16 "
           "medians jointly at ≥95% under independent sampling. Each tail uses 0.05/32. "
           "Minimize each endpoint across the eligible builds before dividing opposite "
           "endpoints. Ratios above one favor tep. Profiles ran in separate blocks, "
           "so drift across blocks remains possible. No adjustment across workloads.")
    yield ""
    yield "|Workload|N|tep|GCC|Clang|Rust|Best rival / tep|"
    yield "|---|---:|---:|---:|---:|---:|---:|"
    for (name, n, _, _), group in grouped.items():
        if set(group) != set(profiles):
            raise ValueError(f"missing profile for {name}")
        cells, bounds = [], []
        for lang in labels:
            medians, lows, highs = {}, [], []
            for mode in profiles:
                samples = sorted(group[mode][lang]["ns"])
                count = len(samples)
                k = tail = 0
                while 640 * (tail + comb(count, k)) <= 2**count:
                    tail += comb(count, k)
                    k += 1
                if count < 20 or not k or samples[0] <= 0:
                    raise ValueError(f"insufficient or invalid trials for {name}")
                medians[mode] = median(samples)
                lows.append(samples[k - 1])
                highs.append(samples[-k])
            mode = min(medians, key=medians.get)
            cells.append(f"{medians[mode]/1000:.3f} {mode}")
            bounds.append((medians[mode], min(lows), min(highs)))
        value, low, high = bounds[0]
        other, lower, upper = map(min, zip(*bounds[1:]))
        yield (f"|{name}|{n}|" + "|".join(cells) +
               f"|{other/value:.3f}× [{lower/high:.3f}, {upper/low:.3f}]|")


def publish(sources, out):
    runs = list(read_runs(sources))
    rows = summarize(runs)
    reports = out / "reports/linux-x64-dev3"
    results = out / "results/linux-x64-dev3"
    reports.mkdir(parents=True, exist_ok=True)
    results.mkdir(parents=True, exist_ok=True)
    raw = json.dumps(runs, separators=(",", ":")).replace(str(ROOT), "$ROOT")
    (results / "supplement.json.gz").write_bytes(gzip.compress(raw.encode(), mtime=0))
    with (results / "supplement.csv").open("w") as f:
        writer = csv.DictWriter(f, fieldnames=next(records(rows)), lineterminator="\n")
        writer.writeheader()
        writer.writerows(records(rows))
    with (reports / "SUPPLEMENT.md").open("w") as f:
        table = False
        for line in markdown(rows, "linux-x64-dev3"):
            if line.startswith("# "):
                line = "# Applications, deployment and optional optimization modes"
            if line.startswith("[Offline dashboard]"):
                line = line.replace("Offline dashboard", "Main competition").replace(
                    "measurements.csv", "supplement.csv").replace("raw.json.gz", "supplement.json.gz")
                line += ("\n\nThis separate experiment uses the original five-way harness with 0.8 "
                         "as its historical reference. The checked-in tuning and deployment runs "
                         "used the first dev.3 build. The applications used the final build. "
                         "See the [scope and reproduction notes](../../dev3/STUDIES.md).")
            if not table or not line.startswith("|"):
                f.write("\n" if f.tell() else "")
            print(line, file=f)
            table = line.startswith("|")
        for i, line in enumerate(fastest_modes(runs)):
            if not i:
                print(file=f)
            print(line, file=f)
    print(len(rows), "supplemental rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    publish(args.raw, args.out)
