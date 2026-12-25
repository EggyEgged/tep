"""Validate the raw matched probes and emit a Markdown comparison table."""
import gzip
import json
from pathlib import Path
from statistics import median
import sys

from probe import CASES, PADS, SEED, compare, construction, expected, library, stats

GROUPS = dict(removal=(CASES, expected),
              library=(library.CASES[9:11], library.expected),
              construction=(construction.CASES, construction.expected))


def pilot_clone(_, n, seed):
    values = [seed, 13, 17, 23, seed + 5, 101, 7, 19]
    return sum(values[i % len(values)] for i in range(n))


def instructions(result):
    counts = [r[1] for r in result["counters"]]
    return f"{median(counts):,.0f}" if counts else "–"


def workloads(data):
    """Check the planned sizes and both builds, even if a row is missing."""
    plan = {}
    digests = {"base": set(), "tep": set()}
    for build, info in data["builds"].items():
        profile, group, lang = build.split("/")
        digests[lang].add(info["compiler_sha256"])
        if len({info["offsets"][str(p)][group] for p in PADS}) != len(PADS):
            raise ValueError(f"{build} duplicate code placements")
        if lang == "base":
            if f"{profile}/{group}/tep" not in data["builds"]:
                raise ValueError(f"{build} missing candidate")
            cases, model = GROUPS[group]
            for name, index, n, _ in cases:
                for scale in (1, 2, 4):
                    plan[profile, name, n * scale] = model, index
    if (any(len(hashes) != 1 for hashes in digests.values())
            or len(plan) != len(data["rows"])
            or data["checks"] != len(plan) // 3 * 72 * 2):
        raise ValueError("incomplete probe or inconsistent compiler")
    return plan


def summarize(path):
    with gzip.open(path, "rt") as source:
        data = json.load(source)
    count = data["trials"]
    plan = workloads(data)
    print(f"\n## {path.name} · {count} rounds\n")
    print("| Profile | Work | N | Before µs | After µs | Before / after [interval] "
          "| Instructions before → after | +64 | +144 | +256 | +512 |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for row in data["rows"]:
        model, index = plan.pop((row["profile"], row["name"], row["n"]))
        if "original.clone()" in data.get("source", "") and row["name"] == "clone":
            model = pilot_clone
        if (len(row["seeds"]) != count or row["seeds"][0] != SEED
                or [model(index, row["n"], s) for s in row["seeds"]] != row["checksums"]):
            raise ValueError(f"{path} invalid oracle")
        cells = []
        for pad in PADS:
            pair = row["results"][str(pad)]
            for sample in pair.values():
                calculated = stats(sample["ns"])
                if (any(len(sample[f]) != count for f in ["ns", "wall_ns", "cold_ns", "peak_kib"])
                        or calculated["median"] != sample["stats"]["median"]
                        or calculated["ci99"] != sample["stats"]["ci99"]):
                    raise ValueError(f"{path} invalid timing sample")
            c = compare(pair, ["base"])
            if c != row["comparisons"][str(pad)]:
                raise ValueError(f"{path} invalid comparison")
            label = f"{c['ratio']:.3f}"
            if not pad:
                lo, hi = c["interval"]
                label += f" [{lo:.3f}, {hi:.3f}]"
            if c["decision"] == "base":
                label = "**" + label + "**"
            elif c["decision"] == "inconclusive":
                label += " ?"
            cells.append(label)
        base, after = (row["results"]["0"][k] for k in ("base", "tep"))
        times = [f"{median(s['ns']) / 1000:.3f}" for s in (base, after)]
        counts = f"{instructions(base)} → {instructions(after)}"
        print("| " + " | ".join([row["profile"], row["name"], str(row["n"]), *times,
                                cells[0], counts, *cells[1:]]) + " |")


if __name__ == "__main__":
    if not sys.argv[1:]:
        raise SystemExit("Pass one or more .json.gz files from probe.py")
    print("# Ownership and construction experiments\n")
    print("Each ratio divides the earlier median by the later median within one placement. "
          "A bold ratio flags a slowdown. A question mark indicates an interval spanning equality. "
          "The first times, instructions and interval are for the unmodified link. "
          "Extra columns give ratios for padding in bytes. See the [methods](README.md).")
    for arg in sys.argv[1:]:
        summarize(Path(arg))
