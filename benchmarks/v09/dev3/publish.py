"""Export a complete seven-way sweep, including all losses and raw measurements."""
import argparse
from collections import Counter
import csv
import gzip
import json
from math import comb, isfinite
from pathlib import Path
from statistics import median

from prepare import CONTROLS, GROUPS, PROFILES
from build import HERE, ROOT, SUITE
from measure import SEED, compare
from report import compact, fmt, read_runs, records

LANGS = ("tep", *CONTROLS)
RIVALS = dict(GCC=["gcc"], Clang=["clang"], C=["clang", "gcc"], Rust=["rust"],
              best=["clang", "gcc", "rust"], previous=["tep08"], dev1=["dev1"], dev2=["dev2"])
LABELS = dict(previous="0.8", dev1="dev.1", dev2="dev.2", best="Fastest C or Rust")
DECISIONS = ("tep", "C", "Rust", "inconclusive", "unavailable")


def interval(values):
    # Seven simultaneous intervals. Each tail gets 0.05 / (2 * 7).
    xs = sorted(values)
    n = len(xs)
    k = tail = 0
    while 280 * (tail + comb(n, k)) <= 2**n:
        tail += comb(n, k)
        k += 1
    return (xs[k-1], xs[-k]) if k else (None, None)


def model(name, n):
    """Optimistic partial work budgets following docs/performance/BOTTLENECKS.md."""
    if name in ("vector_add", "dot_product", "polynomial", "midpoint_integral"):
        return n / 4.6, "one ordered addition per cycle"
    if name in ("matrix_multiply", "matrix_transposed"):
        return 2 * n**3 / 8 / 4.6, "eight arithmetic operations per cycle"
    if name == "pointer_chase":
        return n * 16 * 4 / 4.6, "four cycles per dependent L1 hit"
    transfers = {"memory_copy": 16, "memory_fill": 8, "linear_search_miss": 64*8,
                 "sequential_read": 16*8, "vec_owned": 16, "vec_borrowed": 16,
                 "vec_growth": 16}
    if name in transfers:
        return transfers[name] * n / 64 / 4.6, f"{transfers[name]} bytes per element at 64 B/cycle"
    return None, None


def summarize(run):
    args = run["metadata"]["args"]
    trials = args["trials"]
    expected = {(p, m.__name__, name, base*scale, category): (m, which)
                for p in PROFILES for m in GROUPS for name, which, base, category in m.CASES
                if not args["cases"] or name in args["cases"] for scale in (1, 2, 4)}
    checksums = {}
    rows = []
    for row in run["rows"]:
        item = {k: row[k] for k in ("profile", "group", "name", "n", "category")}
        key = tuple(item.values())
        if key not in expected or tuple(row["results"]) != LANGS:
            raise ValueError(f"unknown, duplicate or incomplete comparison {key}")
        module, which = expected.pop(key)
        query = module, which, row["n"]
        if query not in checksums:
            checksums[query] = module.expected(which, row["n"], SEED)
        if row["seed"] != SEED or row["checksum"] != checksums[query]:
            raise ValueError(f"independent oracle mismatch for {key}")
        order = row["order"]
        if len(order) != trials * len(LANGS) or any(
                sorted(order[i:i+7]) != list("0123456") for i in range(0, len(order), 7)):
            raise ValueError(f"incomplete interleaving {key}")
        results, samples = {}, {}
        for lang, sample in row["results"].items():
            if (any(len(sample[k]) != trials for k in ("ns", "cold_ns", "peak_kib", "wall_ns"))
                    or not all(isfinite(t) and t > 0 for t in sample["ns"])):
                raise ValueError(f"invalid trials for {key} {lang}")
            build = run["builds"][f"{row['profile']}/{row['group']}/{lang}"]
            metrics = compact(row, sample, build)
            metrics["low"], metrics["high"] = bounds = interval(sample["ns"])
            results[lang] = metrics
            samples[lang] = dict(ns=sample["ns"], stats=dict(median=metrics["median"], ci99=bounds))
        comparisons = {k: compare(samples, group) for k, group in RIVALS.items()}
        flags = []
        for old in ("dev2", "tep08"):
            comp = comparisons["previous" if old == "tep08" else old]
            if comp["decision"] == old:
                flags.append("time" if old == "dev2" else "time vs 0.8")
            for metric, limit in (("allocations", 1), ("allocated_bytes", 1.05), ("stripped_bytes", 1.05)):
                if results["tep"][metric] > results[old][metric] * limit:
                    flags.append(metric + " vs " + ("dev.2" if old == "dev2" else "0.8"))
        estimate, work = model(row["name"], row["n"])
        item.update(run=args["id"], comparisons=comparisons, flags=flags, results=results,
                    estimate_ns=estimate, model=work, source_run=row.get("source_run", args["id"]))
        rows.append(item)
    if not rows or expected:
        raise ValueError(f"incomplete run, missing {len(expected)} rows")
    return rows


def counts(rows, rival):
    return Counter(row["comparisons"][rival]["decision"] for row in rows)


def delta(row, field):
    new, old = (row["results"][k][field] for k in ("tep", "dev2"))
    return "—" if new is None or old is None else f"{new-old:+z,.1f}"


def table(rows, run, name, first, has_first):
    args = run["metadata"]["args"]
    heading = "Initial reserve experiment" if first else "Native execution"
    yield f"# {heading} · tep 0.9.0-dev.3"
    if first:
        yield ("**Superseded candidate.** These results preserve the initial reserve lowering. "
               "[Open the final results](REPORT.md) for the revised candidate.")
        links = "[Initial dashboard](first.html)"
    else:
        links = f"[Offline dashboard](index.html) · [CSV](../../results/{name}/measurements.csv)"
        if has_first:
            links += " · [Initial experiment](FIRST.md)"
    archive = "first" if first else "raw"
    yield (f"{links} · [Raw trials](../../results/{name}/{archive}.json.gz) · "
           "[Reproduction](../../dev3/README.md) · [Generated code](../../../../docs/performance/CODEGEN.md)")
    yield (f"{len(rows)} workload, size and profile combinations. Each median uses {args['trials']} "
           "fresh processes. Each process makes two warmup calls before the timed batch. "
           "Ratios divide the rival median by dev.3. A value above one favors dev.3. "
           "Where available, intervals cover all seven population medians within a row at ≥95% under stable "
           "independent sampling. Results across the suite have no joint guarantee. "
           "Small differences require separate confirmation across code placements.")
    if run.get("reuse", {}).get("groups"):
        groups = ", ".join(run["reuse"]["groups"])
        yield (f"Reused measurements from {args['reuse']} for {groups}. All seven timed binaries "
               "and all seven allocation links in each reused group had identical SHA-256 hashes. "
               "Changed groups were repeated in full. The CSV identifies each trial source. "
               "Build observations describe the candidate rebuild.")
    yield "## Decisions"
    yield ("C uses the faster observed C compiler. The fastest-rival comparison uses all three controls. "
           "A loss names the language of the lowest observed competitor median. Another competitor may "
           "be statistically indistinguishable. Previous tep versions have separate comparisons.")
    yield "|Profile|Rival|dev.3 wins|C leads|Rust leads|Earlier tep leads|Inconclusive|Unavailable|"
    yield "|---|---|---:|---:|---:|---:|---:|---:|"
    for profile in (*PROFILES, "Both"):
        selected = [r for r in rows if profile == "Both" or r["profile"] == profile]
        for rival in RIVALS:
            c = counts(selected, rival)
            old = c["tep08"] + c["dev1"] + c["dev2"]
            yield (f"|{profile}|{LABELS.get(rival, rival)}|{c['tep']}|{c['C']}|{c['Rust']}|"
                   f"{old}|{c['inconclusive']}|{c['unavailable']}|")
    yield "## Wins by implementation class"
    yield ("These columns count separate wins against each language. Only means the other "
           "comparison did not establish a win. A row beating one language can lose to the other.")
    yield "|Profile|Class|Both|C only|Rust only|Neither|"
    yield "|---|---|---:|---:|---:|---:|"
    for profile in PROFILES:
        for category in ("A", "B", "C", "All"):
            part = [r for r in rows if r["profile"] == profile and category in (r["category"], "All")]
            c = Counter(tuple(r["comparisons"][k]["decision"] == "tep" for k in ("C", "Rust"))
                        for r in part)
            yield f"|{profile}|{category}|{c[True,True]}|{c[True,False]}|{c[False,True]}|{c[False,False]}|"
    yield "## Resource scope"
    samples = [s for r in rows for s in r["results"].values()]
    valid = sum(s["counter_samples"] for s in samples)
    yield (f"Hardware counters were available for {valid:,} of {len(samples)*args['trials']:,} processes. "
           "Counters cover user mode on the calling thread. Allocator wrappers cover direct requests only. "
           "Peak RSS includes the process. Stripped sizes and setup builds each describe a whole group. "
           "Builds are single observations.")
    for field, label, unit, scale in (("cpu_khz", "First CPU frequency", " GHz", 1e6),
                                      ("package_millic", "Package temperature", " °C", 1e3),
                                      ("load_1m", "One-minute system load", "", 1)):
        values = [v for r in run["rows"] for v in (r[field] if field == "package_millic" else [r[field]])
                  if v is not None]
        if values:
            yield (f"{label} sampled after each row ranged from {min(values)/scale:.2f} to "
                   f"{max(values)/scale:.2f}{unit} with median {median(values)/scale:.2f}{unit}.")
    yield "### Linked bytes and setup time"
    yield ("Each cell pairs stripped executable bytes and build milliseconds. Controls and "
           "candidate were built in separate stages. Use repeated compiler tests for latency claims.")
    yield "|Profile|Group|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|"
    yield "|---|---|---:|---:|---:|---:|---:|---:|---:|"
    for profile, group in dict.fromkeys((r["profile"], r["group"]) for r in rows):
        cells = [profile, group]
        for lang in LANGS:
            build = run["builds"][f"{profile}/{group}/{lang}"]
            cells.append(f"{build['stripped_bytes']:,} / {build['build_ns']/1e6:.1f}")
        yield "|" + "|".join(cells) + "|"
    yield "## Regression ledger"
    yield ("Time flags require an interval below one. Resource flags mark an increase in direct "
           "allocation count or over 5% growth in requested bytes or stripped size. A single "
           "binary change can flag several rows. Deltas subtract dev.2 from dev.3 per-call "
           "counter medians. Review placement and sampling before attribution.")
    yield "|Profile|Workload|N|dev.2 / dev.3|0.8 / dev.3|Δ cycles|Δ instructions|Δ branch misses|Δ cache misses|Flags|"
    yield "|---|---|---:|---|---|---:|---:|---:|---:|---|"
    for r in sorted(rows, key=lambda row: "time" not in row["flags"]):
        if r["flags"]:
            c = r["comparisons"]
            flags = ", ".join("time vs dev.2" if f == "time" else f for f in r["flags"])
            changes = "|".join(delta(r, k) for k in ("cycles", "instructions", "branch_misses", "cache_misses"))
            yield (f"|{r['profile']}|{r['name']}|{r['n']}|{fmt(c['dev2'])}|{fmt(c['previous'])}|{changes}|{flags}|")
    yield "## Per-call median times in µs"
    yield ("A includes idiomatic library and systems code, B uses matched algorithms and C covers "
           "explicit optimized variants. All include input generation, work, observation and teardown.")
    for profile in PROFILES:
        for category in ("A", "B", "C"):
            part = [r for r in rows if r["profile"] == profile and r["category"] == category]
            if not part:
                continue
            yield f"### {profile} · {category}"
            c = counts(part, "best")
            yield " · ".join(f"{key} {c[key]}" for key in DECISIONS)
            yield "|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|"
            yield "|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|"
            for r in part:
                cells = [r["name"], str(r["n"])]
                cells.extend(f"{r['results'][lang]['median']/1000:.4f}" for lang in LANGS)
                cells.extend(fmt(r["comparisons"][k]) for k in ("dev2", "best"))
                yield "|" + "|".join(cells) + "|"


def publish(run, out, name, first=False):
    rows = summarize(run)
    results, reports = (out / d / name for d in ("results", "reports"))
    for folder in (results, reports):
        folder.mkdir(parents=True, exist_ok=True)
    raw = results / ("first.json.gz" if first else "raw.json.gz")
    csv_path = results / "measurements.csv"
    markdown = reports / ("FIRST.md" if first else "REPORT.md")
    dashboard = reports / ("first.html" if first else "index.html")
    has_first = (reports / "first.html").exists()
    if any(p.exists() for p in (raw, markdown, dashboard)) or (not first and csv_path.exists()):
        raise FileExistsError("use a new report ID to preserve previous measurements")
    data = json.dumps(run, separators=(",", ":")).replace(str(ROOT), "$ROOT")
    raw.write_bytes(gzip.compress(data.encode(), mtime=0))
    if not first:
        with csv_path.open("w", newline="") as file:
            writer = csv.DictWriter(file, fieldnames=[*next(records(rows)), "estimate_ns", "model", "source_run"],
                                    lineterminator="\n")
            writer.writeheader()
            for row in rows:
                for record in records([row]):
                    writer.writerow(dict(record, estimate_ns=row["estimate_ns"], model=row["model"],
                                         source_run=row["source_run"]))
    with markdown.open("w") as file:
        in_table = False
        for line in table(rows, run, name, first, has_first):
            if file.tell() and not (in_table and line.startswith("|")):
                print(file=file)
            print(line, file=file)
            in_table = line.startswith("|")
    template = (HERE / "dashboard.html").read_text()
    if first:
        template = template.replace("REPORT.md", "FIRST.md")
        template = template.replace("<!--STUDY-->", '<p><b>Superseded candidate · initial reserve experiment</b> '
                                    '<a href="index.html">Open final results ↗</a></p>')
    elif has_first:
        template = template.replace("<!--STUDY-->", '<p><a href="first.html">Initial reserve experiment ↗</a></p>')
    embedded = json.dumps(rows, separators=(",", ":")).replace("<", "\\u003c")
    machine = json.dumps(run.get("machine", {}), separators=(",", ":")).replace("<", "\\u003c")
    template = template.replace("<!--MACHINE-->", f'<script id="machine" type="application/json">{machine}</script>')
    dashboard.write_text(template.replace("__STAGES__", "[]").replace("__DATA__", embedded))
    print(len(rows), "rows in", reports)
    for rival in RIVALS:
        print(rival, counts(rows, rival))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("--out", type=Path, default=SUITE)
    parser.add_argument("--id", required=True)
    parser.add_argument("--first", action="store_true", help="archive the superseded reserve experiment")
    args = parser.parse_args()
    if not args.id or not all(c.isalnum() or c in "_-" for c in args.id):
        parser.error("invalid report ID")
    run, = read_runs([args.raw])
    publish(run, args.out, args.id, args.first)
