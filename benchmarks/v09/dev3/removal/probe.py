"""Compare matched tep builds on extraction and collection kernels, pinned to one Linux CPU."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parents[1] / sub) for sub in ("harness", "profiling")]
import library
import construction
from build import ROOT, SUITE, build, digest
from layout import relink
from measure import ORDER, SEED, compare, launch, ordered, stats, verify

CASES = [("truncate", 0, 4096, "A"), ("pop", 1, 4096, "A")]
PADS = (0, 64, 144, 256, 512)


def expected(which, n, seed):
    values = [i ^ seed for i in range(n)]
    if which == 0:
        kept = values[:seed % (n // 2 + 1)]
        return len(kept) ^ kept[-1] if kept else 0
    return sum(i * x for i, x in enumerate(values, 1))


def trial(launcher, work, paths, case, n, oracle, trials, rng):
    name, index, base, _ = case
    reps = (96 if base == 4096 else 20) * base // n
    seeds = [SEED] + [rng.randint(1, 65535) for _ in range(trials - 1)]
    checks = [oracle(index, n, seed) for seed in seeds]
    results = {}
    for label in paths:
        lang, pad = label
        results.setdefault(pad, {})[lang] = dict(
            ns=[], cold_ns=[], peak_kib=[], wall_ns=[], counters=[])
    for i, label in ordered(paths, trials, rng):
        lang, pad = label
        r = results[pad][lang]
        cmd = [paths[label], index, n, seeds[i], checks[i], reps]
        wall, peak, output = launch(launcher, cmd, work, expected=None)
        elapsed, first, *events = map(int, output.split())
        r["ns"].append(elapsed / reps)
        r["cold_ns"].append(first)
        r["peak_kib"].append(peak)
        r["wall_ns"].append(wall)
        if len(events) == 4:
            r["counters"].append([v / reps for v in events])
        else:
            r["perf_status"] = events[0]
    ratios = {}
    for pad, pair in results.items():
        for lang, r in pair.items():
            alloc = paths[lang, 0].parent / "alloc"
            calls, size = subprocess.check_output(
                [alloc, *map(str, [index, n, SEED, checks[0], 1])]).split()
            r.update(stats=stats(r["ns"]), allocations=int(calls), bytes_requested=int(size))
        ratios[pad] = compare(pair, ["base"])
    print(name, n, [round(r["ratio"], 3) for r in ratios.values()], flush=True)
    return dict(name=name, n=n, seeds=seeds, checksums=checks, reps=reps,
                results=results, comparisons=ratios)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new directory for objects, binaries and results")
    parser.add_argument("--base", type=Path, default=ROOT / "target/dev3/dev2/tep")
    parser.add_argument("--base-root", type=Path, default=ROOT / "target/dev3/dev2")
    parser.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    parser.add_argument("--candidate-root", type=Path, default=ROOT)
    parser.add_argument("--cpu", type=int, required=True)
    parser.add_argument("--trials", type=int, default=60)
    parser.add_argument("--profiles", nargs="+", choices=["portable", "native"],
                        default=["portable", "native"])
    parser.add_argument("--groups", nargs="+", choices=["removal", "library", "construction"],
                        default=["removal", "library", "construction"])
    args = parser.parse_args()
    if args.trials < 20:
        parser.error("use at least 20 trials")
    work = args.work.resolve()
    work.mkdir(parents=True)
    timing = ROOT / "target/v09/.timing"
    timing.parent.mkdir(exist_ok=True)
    lock = timing.open("a")
    fcntl.flock(lock, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(ORDER)
    launcher = work / "launch"
    subprocess.run(["clang", "-O2", SUITE / "harness/launch.c", "-o", launcher], check=True)
    data = dict(cpu=args.cpu, trials=args.trials, order=ORDER, builds={}, rows=[], checks=0,
                host=Path("/proc/cpuinfo").read_text().split("\n\n")[0],
                clang=subprocess.check_output(["clang", "--version"], text=True))
    groups = [("removal", sys.modules[__name__], CASES),
              ("library", library, library.CASES[9:11]),
              ("construction", construction, construction.CASES)]
    for profile in args.profiles:
        for group, module, cases in groups:
            if group not in args.groups:
                continue
            bins, paths = {}, {}
            for lang, compiler, root in (("base", args.base, args.base_root),
                                         ("tep", args.candidate, args.candidate_root)):
                folder = work / profile / group / lang
                bins[lang] = folder
                info = build(folder, group, lang, compiler.resolve(), root.resolve(), profile)
                data["builds"][f"{profile}/{group}/{lang}"] = info
                info.update(compiler_sha256=digest(compiler), object_sha256=digest(folder / "kernel.o"),
                            offsets={})
                for pad in PADS:
                    exe = relink(folder, folder / f"pad-{pad}", pad)
                    paths[lang, pad] = exe
                    symbols = subprocess.check_output(["nm", "-n", exe], text=True).splitlines()
                    info["offsets"][pad] = {s.split()[-1]: s.split()[0] for s in symbols if
                        s.endswith((" removal", " construction", " library", "tep.heap", "BinaryHeap.pop",
                                    "tep.distinct", "Vec.sort_unstable", "Vec.dedup_by"))}
                if len({d[group] for d in info["offsets"].values()}) != len(PADS):
                    raise RuntimeError("code placements were not distinct")
            data["checks"] += verify(module, cases, bins, 64)
            print(profile, group, flush=True)
            for case in cases:
                for scale in (1, 2, 4):
                    row = trial(launcher, work, paths, case, case[2] * scale,
                                module.expected, args.trials, rng)
                    data["rows"].append(dict(profile=profile, **row))
    with gzip.open(work / "removal.json.gz", "xt") as f:
        json.dump(data, f, separators=(",", ":"))


if __name__ == "__main__":
    main()
