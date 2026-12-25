"""Repeat the reserve/copy experiment with five placements and varying pieces."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp

from placements import ROOT, ORDER, digest, ordered, relocate, stats
from measure import SEED
import library


def run(args):
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(ORDER)
    record = dict(seed=ORDER, cpu=args.cpu, builds={}, rows=[])
    for profile in ("portable", "native"):
        paths = {}
        for label, folder in (("dev2", args.controls), ("first", args.first), ("final", args.final)):
            lang = "dev2" if label == "dev2" else "tep"
            directory = folder.resolve() / f"{profile}-library" / lang
            work = args.work.resolve() / profile / label
            work.mkdir(parents=True)
            addresses = set()
            for offset in (0, 64, 144, 256, 512):
                name = f"{label}-{offset}"
                exe = relocate(directory, lang, work, offset)
                nm = sp.check_output(["nm", "-nS", exe], text=True)
                symbol = "library" if args.regressions else "tep.text_work"
                address, size, *_ = next(line.split() for line in nm.splitlines()
                                         if line.endswith(" " + symbol))
                addresses.add(address)
                record["builds"][f"{profile}/{name}"] = dict(
                    executable=digest(exe), obj=digest(directory / "kernel.o"),
                    address=int(address, 16), size=int(size, 16))
                paths[name] = exe
            if len(addresses) != 5:
                raise ValueError("duplicate placements")
        # Fixed-input confirmations use the exact main-grid dataset.
        # Vary the seed separately to test data dependence.
        cases = [(21, 1, 220, True), (25, 1, 100, True)]
        if args.regressions:
            cases = [(5, 2, 32, False), (5, 2, 32, True),
                     (30, 4, 9, False), (3, 2, 48, False), (19, 2, 60, False)]
        for which, scale, reps, varied in cases:
            name, _, base, _ = library.CASES[which]
            n = base * scale
            seeds = [rng.randrange(1, 65536) for _ in range(60)] if varied else [SEED] * 60
            expected = [library.expected(which, n, s) for s in seeds]
            results = {k: dict(ns=[], counters=[]) for k in paths}
            for i, key in ordered(paths, 60, rng):
                cmd = [paths[key], *map(str, (which, n, seeds[i], expected[i], reps))]
                ns, _, *events = map(int, sp.check_output(cmd, timeout=20).split())
                results[key]["ns"].append(ns / reps)
                if len(events) == 4:
                    results[key]["counters"].append([v / reps for v in events])
            for sample in results.values():
                sample["stats"] = stats(sample["ns"])
            record["rows"].append(dict(name=name, n=n, profile=profile, seeds=seeds,
                                       expected=expected, reps=reps, results=results))
            print(profile, name, [round(r["stats"]["median"]) for r in results.values()], flush=True)
    output = "regressions.json.gz" if args.regressions else "text-layout.json.gz"
    (args.work / output).write_bytes(gzip.compress(json.dumps(record).encode(), mtime=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("controls", "first", "final", "work"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--cpu", type=int, default=4)
    parser.add_argument("--regressions", action="store_true")
    with (ROOT / "target/v09/.timing").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(parser.parse_args())
