"""Fresh fixed-count channel transfers and repeated, checked worker dispatch."""
import argparse
import fcntl
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import random
from statistics import median
import subprocess as sp

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LAB = ROOT / "target/dev6"
WORK = LAB / "sync"
IMPL = ("dev5", "dev6", "gcc", "clang", "rust")
ROUNDS = 15
CPU = sorted(os.sched_getaffinity(0))


def topology():
    # Prefer separate physical cores before sharing hardware threads.
    physical, siblings, seen = [], [], set()
    for number in CPU:
        path = Path(f"/sys/devices/system/cpu/cpu{number}/topology/thread_siblings_list")
        key = path.read_text().strip() if path.is_file() else str(number)
        (siblings if key in seen else physical).append(number)
        seen.add(key)
    return physical + siblings


def cases():
    for kind, p, c, cap, width, n, skew in [
        ("spsc", 1, 1, 64, 1, 32768, 0),
        ("mpsc", 4, 1, 64, 1, 16384, 0),
        ("spmc", 1, 4, 64, 1, 16384, 0),
        ("mpmc", 4, 4, 64, 1, 16384, 0),
        ("skew", 4, 4, 64, 1, 16384, 1),
        ("unbounded", 2, 2, -1, 1, 16384, 0),
        ("rendezvous", 1, 1, 0, 1, 1024, 0),
        ("single_slot", 1, 1, 1, 1, 1024, 0),
        ("spsc_large", 1, 1, 63, 64, 8192, 0),
        ("mpmc_large", 4, 4, 63, 64, 8192, 0),
    ]:
        yield "channel_" + kind, ["channel", n, p, c, cap, skew, width], p + c, 1
    for p in sorted({1, 2, 4, len(CPU)}):
        if p > len(CPU):
            continue
        for n, reps in [(256, 32), (4096, 16), (16384, 8), (65536, 6), (262144, 4)]:
            yield "compute", ["compute", n, p, (n + p * 4 - 1) // (p * 4), 16, reps, 1], p, reps
        yield "weak", ["weak", 32768 * p, p, 8192, 16, 5, 1], p, 5
        yield "stream", ["stream", 4194304, p, 131072, 0, 4, 1], p, 4
        yield "tiny", ["tiny", 16384, p, 1, 0, 4, 1], p, 4
    if len(CPU) >= 4:
        for n in (4096, 8192):
            yield "tiny", ["tiny", n, 4, 1, 0, 4, 1], 4, 4


def interval(samples):
    # Nonparametric interval for the paired median. The binomial tail
    # through three successes in 15 trials has probability 576/32768.
    ranked = sorted(samples)
    assert len(ranked) == 15
    return [ranked[7], ranked[3], ranked[11]]


def run(case, rng, seed, directory=WORK):
    name, params, workers, reps = case
    width = params[-1]
    affinity = topology()[:workers]
    os.sched_setaffinity(0, affinity)
    samples = {impl: [] for impl in IMPL}
    order = []
    for trial in range(ROUNDS):
        sequence = rng.sample(IMPL, len(IMPL))
        order.append(sequence)
        checks = set()
        for impl in sequence:
            cmd = [directory / f"{impl}-{width}", *map(str, params), str(seed + trial)]
            output = list(map(int, sp.check_output(cmd, timeout=30).split()))
            assert len(output) == 8 and output[2] > 0
            samples[impl].append(output)
            checks.add(output[0])
        if len(checks) != 1:
            raise ValueError((name, trial, checks))
    ratios = {k: interval([b[2] / a[2] for a, b in zip(samples["dev6"], v, strict=True)])
              for k, v in samples.items() if k != "dev6"}
    times = {k: median(r[2] for r in v) / reps for k, v in samples.items()}
    n = params[1]
    return dict(name=name, params=params, n=n, workers=workers, affinity=affinity,
                ops=n, unit="messages" if params[0] == "channel" else "elements",
                reps=reps, time_ns=times, ratios=ratios, samples=samples,
                order=order, seed=seed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=18761)
    parser.add_argument("--out", type=Path, default=WORK / "raw.json.gz")
    args = parser.parse_args()
    if len(CPU) > 64:
        parser.error("limit to <=64 logical cores with taskset for the fixed worker arrays")
    if args.out.exists():
        parser.error("supply a fresh --out path")
    with (LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        binaries = [WORK / f"{k}-{w}" for k in IMPL for w in (1, 64)]
        hashes = {b.name: hashlib.sha256(b.read_bytes()).hexdigest() for b in binaries}
        tools = {cc: sp.check_output([cc, "--version"], text=True).splitlines()[0]
                 for cc in ("gcc", "clang", "rustc")}
        meta = dict(seed=args.seed, cpu=topology(), platform=platform.platform(),
                    model=next(x for x in Path("/proc/cpuinfo").read_text().splitlines()
                               if x.startswith("model name")),
                    tools=tools, sha256=hashes, sizes={b.name: b.stat().st_size for b in binaries},
                    rounds=ROUNDS, coverage=1 - 2 * 576 / 32768,
                    fields="checksum cold_ns warm_ns teardown_ns cpu_us voluntary involuntary rss_kib")
        rng = random.Random(args.seed)
        ordered = list(cases())
        rng.shuffle(ordered)
        results = dict(metadata=meta, rows=[])
        for case in ordered:
            row = run(case, rng, args.seed)
            results["rows"].append(row)
            print(row["name"], row["n"], row["workers"],
                  [round(x, 2) for x in row["ratios"]["dev5"]], flush=True)
        args.out.write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))


if __name__ == "__main__":
    main()
