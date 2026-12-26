"""Compare the two callback policies against controls using matched CLI arguments."""
import fcntl
import gzip
import hashlib
import json
import os
import random
import subprocess as sp
import run


def archive(rows, direct, out):
    order = random.Random(438)
    data = dict(seed=913, order_seed=438, trials=15, reps=4, cpus=[4, 0, 2, 6],
                fields="batch_ns cold_ns user_cycles instructions branch_misses cache_misses",
                hashes={}, rows=rows)
    for profile in ("portable", "native"):
        data["hashes"][profile] = {
            k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in images(profile, direct).items()
        }
    for row in rows:
        impl = list(row["samples"])
        row["order"] = [order.sample(impl, len(impl)) for _ in range(15)]
    with out.open("xb") as f:
        f.write(gzip.compress(json.dumps(data).encode(), mtime=0))


def images(profile, direct):
    base = run.LAB / f"main/{profile}-systems"
    paths = {k: base/k/"bench" for k in ("dev5", "tep", "gcc", "clang", "rust")}
    paths["direct"] = direct[profile]
    return paths


def main():
    profiles = ("portable", "native")
    direct = {p: run.LAB/f"final/{p}-systems/tep/bench" for p in profiles}
    order = random.Random(438)
    rows = []
    out = run.WORK / "callback-trial.json.gz"
    if out.exists():
        raise ValueError("supply a fresh output")
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.sched_setaffinity(0, [4, 0, 2, 6])
        for profile in profiles:
            bins = images(profile, direct)
            for p, case in ((1, 6), (2, 7), (4, 8)):
                for n in (65536, 131072, 262144):
                    samples = {k: [] for k in bins}
                    want = sum(((i + 913) * 37 % 1009)**2 for i in range(n))
                    args = list(map(str, (case, n, 913, want, 4)))
                    for _ in range(15):
                        for k in order.sample(list(bins), len(bins)):
                            data = sp.check_output([bins[k], *args], timeout=30)
                            samples[k].append(list(map(int, data.split())))
                    rows.append(dict(profile=profile, p=p, n=n, samples=samples))
        archive(rows, direct, out)


if __name__ == "__main__":
    main()
