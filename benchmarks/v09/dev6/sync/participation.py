"""Explain timing losses at two workers. Use unmodified matrix images for timing."""
import fcntl
import gzip
import hashlib
import json
import os
import random
import statistics as st
import subprocess as sp
import run

LAB = run.LAB / "main"
WORK = run.WORK
OUT = WORK / "participation.json.gz"
TRIALS = 21
REPS = 4


def build(profile):
    paths = {}
    for lang in ("dev5", "tep"):
        folder = LAB / f"{profile}-systems" / lang
        observed = WORK / f"trace-{profile}-{lang}"
        sp.run(["clang", "-O3", "-Wl,--gc-sections", "-Wl,--wrap=tep_rt_par_for_chunks",
                run.HERE / "participation.c", folder / "driver.o", folder / "kernel.o",
                folder / "host.o", "-lsqlite3", "-pthread", "-ldl", "-lm", "-o", observed],
               check=True)
        paths[lang] = folder / "bench", observed
    return paths


def main():
    if OUT.exists():
        raise ValueError("supply a fresh output")
    rng = random.Random(23987)
    result = dict(seed=913, trials=TRIALS, reps=REPS, rows=[])
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for profile in ("portable", "native"):
            paths = build(profile)
            for n in (131072, 262144):
                want = sum(((i + 913) * 37 % 1009)**2 for i in range(n))
                cmd = list(map(str, (7, n, 913, want, REPS)))
                for cpus in ([0, 2, 4, 6], [0, 2]):
                    os.sched_setaffinity(0, cpus)
                    row = dict(profile=profile, n=n, cpus=cpus, entries={})
                    for lang, (bench, observed) in paths.items():
                        row["entries"][lang] = dict(samples=[], counts=[],
                            sha256=hashlib.sha256(bench.read_bytes()).hexdigest())
                    for i in range(TRIALS):
                        for lang in rng.sample(list(paths), 2):
                            bench, _ = paths[lang]
                            ns, first, *counters = map(int, sp.check_output([bench, *cmd]).split())
                            row["entries"][lang]["samples"].append([ns/REPS, first, *counters])
                    for lang in paths:
                        _, observed = paths[lang]
                        for _ in range(6):
                            trial = sp.run([observed, *cmd], capture_output=True, check=True)
                            for line in trial.stderr.splitlines():
                                counts = list(map(int, line.split()))
                                assert sum(counts) == 8
                                row["entries"][lang]["counts"].append(counts)
                        entry = row["entries"][lang]
                        print(profile, n, cpus, lang, st.median(s[0] for s in entry["samples"]),
                              st.mean(sum(x > 0 for x in s) for s in entry["counts"]),
                              st.mean(s[0] for s in entry["counts"]), flush=True)
                    result["rows"].append(row)
    OUT.write_bytes(gzip.compress(json.dumps(result).encode(), mtime=0))


if __name__ == "__main__":
    main()
