"""Controlled code-position experiment. No test code or padding enters shipping builds."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
from build import ROOT, digest
from measure import SEED, ORDER, launch, ordered, stats
import compute
import library


def relink(path, dest, padding):
    if padding == 0:
        return path / "bench"
    anchor = dest.with_suffix(".o")
    # Retain an unreachable input section before the kernel's text. Leave
    # driver, kernel, runtime, optimizer and data selection untouched.
    stub = f'.section .text.layout,"ax"\n.globl layout_pad\nlayout_pad:\n.fill {padding},1,0x90\n'
    subprocess.run(["clang", "-x", "assembler", "-c", "-", "-o", anchor],
                   input=stub.encode(), check=True)
    subprocess.run(["clang", "-Wl,--gc-sections,-u,layout_pad", "driver.o", anchor,
                    "kernel.o", "host.o", "-pthread", "-ldl", "-lm", "-o", dest],
                   cwd=path, check=True)
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path, help="directory with portable and native runs")
    parser.add_argument("--cpu", type=int, required=True)
    parser.add_argument("--trials", type=int, default=20)
    args = parser.parse_args()
    lock = (ROOT / "target/v09/.timing").open("w")
    fcntl.flock(lock, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(ORDER)
    data = []
    for profile, group, case, symbol in (
            ("portable", compute, 11, "tep.sift"),
            ("portable", library, 10, "Vec.sort_unstable"),
            ("native", library, 9, "tep.heap"),
            ("native", library, 19, "tep.outcomes")):
        name, index, n, _ = group.CASES[case]
        expected = group.expected(index, n, SEED)
        run = args.runs.resolve() / profile
        directory = run / f"{profile}-{group.__name__}"
        with tempfile.TemporaryDirectory() as tmp:
            binaries, results = {}, {}
            for lang in ("tep08", "tep"):
                path = directory / lang
                for padding in (0, 64, 144, 256, 512):
                    label = f"{lang}-{padding}"
                    exe = relink(path, Path(tmp) / label, padding)
                    symbols = subprocess.check_output(["nm", "-n", exe], text=True).splitlines()
                    offset, = [x.split()[0] for x in symbols if x.endswith(symbol)]
                    binaries[label] = exe
                    results[label] = dict(offset=offset, object_sha256=digest(path / "kernel.o"),
                                          padding=padding, ns=[], branch_misses=[], instructions=[])
            reps = 120
            for _, label in ordered(binaries, args.trials, rng):
                cmd = [binaries[label], index, n, SEED, expected, reps]
                _, _, out = launch(run / "launch", cmd, Path(tmp), expected=None)
                elapsed, _, *events = map(int, out.split())
                result = results[label]
                result["ns"].append(elapsed / reps)
                if len(events) == 4:
                    result["instructions"].append(events[1] / reps)
                    result["branch_misses"].append(events[2] / reps)
            for r in results.values():
                r["stats"] = stats(r["ns"])
            print(name, [(l, round(v["stats"]["median"]), round(median(v["branch_misses"]))
                          if v["branch_misses"] else None) for l, v in results.items()], file=sys.stderr)
            data.append(dict(name=name, profile=profile, symbol=symbol, n=n, reps=reps, seed=SEED,
                             checksum=expected, results=results))
    print(json.dumps(dict(rows=data, cpu=args.cpu, order_seed=ORDER)))


if __name__ == "__main__":
    main()
