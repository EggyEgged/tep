"""Recheck ownership latency without a preceding timed check, then count events."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
from tempfile import TemporaryDirectory

from latency import ORDER, ROOT, SUITE, digest, ordered, stats, wide


def parse(line):
    phase, ns, calls = line.split()
    if phase != "ownership" or int(calls) <= 0:
        raise ValueError(line)
    return int(ns), int(calls)


def measure(args, tmp):
    os.sched_setaffinity(0, {args.cpu})
    probes = {"dev2": args.baseline_probe.resolve(), "dev3": args.candidate_probe.resolve()}
    hashes = {k: digest(v) for k, v in probes.items()}
    source = tmp / "wide.tep"
    source.write_text(wide(1024))
    rows = {k: dict(ns=[], hardware=[]) for k in probes}
    rng = random.Random(ORDER)
    for i, key in ordered(probes, args.trials + 2, rng):
        ns, calls = parse(sp.check_output([probes[key], source, "ownership"], text=True))
        if i >= 2:
            rows[key]["ns"].append(ns / calls)

    observer = tmp / "observer"
    sp.run(["cc", "-std=c17", "-O2", SUITE / "dev2/competition_census.c",
            "-o", observer], check=True)
    # perf events cover the whole process. Measure setup alone, then with
    # 32 batches. The phase probe drops the first call of every batch.
    for _, key in ordered(probes, 7, rng):
        pair = {}
        for batches, name in [(0, "setup"), (32, "repeated")]:
            command = [observer, "hardware", probes[key], source, *(["ownership"] * batches)]
            lines = sp.check_output(command, text=True).splitlines()
            if len(lines) != batches + 1:
                raise ValueError(lines)
            counters = json.loads(lines[-1])
            counters["calls"] = sum(parse(line)[1] + 1 for line in lines[:-1])
            pair[name] = counters
        rows[key]["hardware"].append(pair)
    for key, row in rows.items():
        if digest(probes[key]) != hashes[key]:
            raise ValueError("probe changed during timing")
        row["stats"] = stats(row["ns"])
        print(key, row["stats"]["median"], row["stats"]["ci99"])
        for counter in ("instructions", "cycles", "cache_misses", "branch_misses"):
            values = [(p["repeated"][counter] - p["setup"][counter]) / p["repeated"]["calls"]
                      for p in row["hardware"]
                      if p["repeated"][counter] is not None and p["setup"][counter] is not None]
            print(counter, len(values), stats(values)["median"] if values else None)
    return dict(rows=rows, sha256=hashes, cpu=args.cpu, warmup=2, order_seed=ORDER)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--cpu", type=int, default=4)
    cli.add_argument("--baseline-probe", type=Path, required=True)
    cli.add_argument("--candidate-probe", type=Path, required=True)
    cli.add_argument("--trials", type=int, default=60)
    cli.add_argument("--out", type=Path, required=True)
    options = cli.parse_args()
    if options.out.exists() or options.trials < 1:
        cli.error("choose a fresh output path and a positive number of trials")
    with (ROOT / "target/v09/.timing").open("a") as lock, TemporaryDirectory() as lab:
        fcntl.flock(lock, fcntl.LOCK_EX)
        results = measure(options, Path(lab))
    options.out.parent.mkdir(parents=True, exist_ok=True)
    options.out.write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))
