#!/usr/bin/env python3
"""Runtime probes, linked directly to the archived and current hosted helpers."""
from pathlib import Path
import argparse
import fcntl
import json
import os
import random
import statistics
import subprocess as sp

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LAB = ROOT / "target/dev6"
NAMES = ["dev5", "separate", "tep"]


def run(dest, cpu):
    dest.mkdir(parents=True, exist_ok=True)
    assert not (dest / "probes.json").exists()
    for name in NAMES:
        inputs = LAB / "base" if name == "dev5" else ROOT
        flags = ["-DPAIR"] if name == "tep" else []
        sp.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", "-ffunction-sections",
                "-fdata-sections", "-Wl,--gc-sections", *flags, "-I", inputs, HERE / "probes.c",
                "-pthread", "-ldl", "-lm", "-o", dest / name], check=True)
    result = {}
    os.sched_setaffinity(0,[cpu])
    with (LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        rng = random.Random(106)
        for case in (0, 1, 2, 80, 4096, 8192, 16384):
            sizes = NAMES if case in (1,2) else ["dev5","tep"]
            rounds = 40000 if case <= 80 else 8000
            trials = {name: [] for name in sizes}
            sums = set()
            for _ in range(9):
                for name in rng.sample(sizes,len(sizes)):
                    cmd = [dest / name, str(case), str(rounds)]
                    total, ns = map(int, sp.check_output(cmd, timeout=20).split())
                    sums.add(total)
                    trials[name].append(ns)
            assert len(sums) == 1
            print(case, {k: round(statistics.median(v) / rounds, 1) for k,v in trials.items()})
            result[case] = dict(rounds=rounds, warmup=256, checksum=sums.pop(), time_ns=trials)
    (dest / "probes.json").write_text(json.dumps(result,indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cpu", type=int, default=4)
    parser.add_argument("--id", default="final-probes")
    args = parser.parse_args()
    assert Path(args.id).name == args.id and args.id not in ("", ".", "..")
    run(LAB / "net" / args.id, args.cpu)
