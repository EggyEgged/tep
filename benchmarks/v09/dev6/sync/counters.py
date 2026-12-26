"""Collect whole-process user counters with inheritance and pthread call counts."""
import fcntl
import gzip
import json
import os
import random
import subprocess as sp
import run

WORK = run.WORK
OUT = WORK / "counters.json.gz"
LOCKS = "pthread_mutex_lock pthread_cond_signal pthread_cond_broadcast pthread_cond_wait pthread_barrier_wait".split()
PERF = "cycles instructions branch_misses cache_misses".split()


def build(kind):
    flags = ["-DLOCKS"] if kind == "locks" else []
    obj = WORK / f"{kind}.o"
    sp.run(["clang", *flags, "-O3", "-c", run.HERE / "counters.c", "-o", obj], check=True)
    wraps = ["main", *(LOCKS if kind == "locks" else [])]
    for lang in run.IMPL:
        if lang == "rust" and kind == "locks":
            continue
        cc = "gcc" if lang == "gcc" else "clang"
        for width in (1, 64):
            objects = [WORK / "probe.o", obj]
            if lang == "rust":
                objects += [WORK / "rust/release/libsync_control.a"]
            else:
                objects += [WORK / f"{lang}-{width}.o"]
            if lang in ("dev5", "dev6"):
                objects += [WORK / f"{lang}-host.o"]
            sp.run([cc, "-Wl,--gc-sections", *[f"-Wl,--wrap={name}" for name in wraps],
                    *objects, "-pthread", "-lm", "-ldl", "-o", WORK / f"{kind}-{lang}-{width}"],
                   check=True)


def main():
    if OUT.exists():
        raise ValueError("supply a fresh workspace")
    data = json.loads(gzip.decompress((WORK / "raw.json.gz").read_bytes()))
    rows = []
    rng = random.Random(57)
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for kind in ("locks", "perf"):
            build(kind)
        for row in data["rows"]:
            if row["workers"] > 4 or row["name"] in ("weak", "stream"):
                continue
            os.sched_setaffinity(0, row["affinity"])
            params = row["params"]
            observations = {}
            for kind in ("perf", "locks"):
                impl = [i for i in run.IMPL if (i, kind) != ("rust", "locks")]
                samples = {i: [] for i in impl}
                for trial in range(5):
                    for i in rng.sample(impl, len(impl)):
                        cmd = [WORK / f"{kind}-{i}-{params[-1]}", *map(str, params),
                               str(row["seed"] + trial)]
                        lines = sp.check_output(cmd, timeout=30).splitlines()
                        assert len(lines) == 2
                        assert int(lines[0].split()[0]) == row["samples"][i][trial][0]
                        values = list(map(int, lines[1].split()))
                        assert len(values) == len(LOCKS if kind == "locks" else PERF)
                        samples[i].append(values)
                observations[kind] = samples
            rows.append(dict(name=row["name"], params=params, **observations))
        out = dict(perf=PERF, locks=LOCKS, rows=rows)
        OUT.write_bytes(gzip.compress(json.dumps(out).encode(), mtime=0))


if __name__ == "__main__":
    main()
