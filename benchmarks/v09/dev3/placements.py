"""Compare unchanged compute objects over five link positions and varied seeds."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess as sp
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
from build import ROOT, digest
from measure import ORDER, ordered, stats
import compute


def relocate(directory, lang, work, pad):
    if not pad:
        return directory / "bench"
    exe = work / f"{lang}-{pad}"
    anchor = exe.with_suffix(".o")
    data = f'.section .text.layout,"ax"\n.globl layout_pad\nlayout_pad:\n.fill {pad},1,0x90\n'
    sp.run(["clang", "-x", "assembler", "-c", "-", "-o", anchor], input=data.encode(), check=True)
    objects = ["kernel.a" if lang == "rust" else "kernel.o"]
    if lang in ("dev2", "tep"):
        objects.append("host.o")
    sp.run(["gcc" if lang == "gcc" else "clang", "-Wl,--gc-sections,-u,layout_pad",
            "driver.o", anchor, *objects, "-pthread", "-ldl", "-lm", "-o", exe],
           cwd=directory, check=True)
    return exe


def run(args):
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(ORDER)
    output = dict(order_seed=ORDER, cpu=args.cpu, builds={}, rows=[])
    for profile in ("portable", "native"):
        work = args.work.resolve() / profile
        work.mkdir(parents=True)
        binaries = {}
        for lang in ["dev2", "tep", "gcc", "clang", "rust"]:
            folder = args.main if lang == "tep" else args.controls
            source = folder.resolve() / f"{profile}-compute" / lang
            obj = digest(source / ("kernel.a" if lang == "rust" else "kernel.o"))
            offsets = set()
            for pad in (0, 64, 144, 256, 512):
                label = f"{lang}-{pad}"
                exe = relocate(source, lang, work, pad)
                rows = sp.check_output(["nm", "-nS", exe], text=True).splitlines()
                addrs = {f[3]: int(f[0], 16) for line in rows if len(f := line.split()) == 4
                         and f[3] in ("compute", "tep.doubles", "tep.sift")}
                offsets.add(addrs["compute"])
                output["builds"][profile + "/" + label] = dict(obj=obj, exe=digest(exe), addrs=addrs)
                binaries[label] = exe
            if len(offsets) != 5:
                raise ValueError((lang, profile, offsets))
        for index, reps in [(2, 300), (3, 340), (4, 900), (5, 175), (12, 1200), (11, 48), (32, 950)]:
            name, _, n, _ = compute.CASES[index]
            inputs = [rng.randrange(1, 65536) for _ in range(args.trials)]
            checks = [compute.expected(index, n, seed) for seed in inputs]
            results = {label: dict(ns=[], counters=[]) for label in binaries}
            for i, label in ordered(binaries, args.trials, rng):
                cmd = [binaries[label], *map(str, (index, n, inputs[i], checks[i], reps))]
                elapsed, _, *events = map(int, sp.check_output(cmd, timeout=20).split())
                result = results[label]
                result["ns"].append(elapsed / reps)
                if len(events) == 4:
                    result["counters"].append([e / reps for e in events])
            for result in results.values():
                result["stats"] = stats(result["ns"])
            output["rows"].append(dict(name=name, n=n, reps=reps, profile=profile,
                                       seeds=inputs, checks=checks, results=results))
            print(profile, name, {lang: [round(median(r["ns"])) for label, r in results.items()
                                        if label.startswith(lang + "-")]
                                  for lang in ["dev2", "tep", "gcc", "clang", "rust"]}, flush=True)
    (args.work / "placements.json.gz").write_bytes(gzip.compress(json.dumps(output).encode(), mtime=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("main", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--trials", type=int, default=60)
    parser.add_argument("--cpu", type=int, default=4)
    with (ROOT / "target/v09/.timing").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(parser.parse_args())
