"""Uncontended empty/full retry costs in a previously multithreaded process."""
import fcntl
import hashlib
import json
import os
import random
import subprocess as sp
import run

OUT = run.WORK / "availability.json"
DEST = run.WORK / "availability"
SEED = 45563
N = 131072


def build():
    DEST.mkdir(exist_ok=True)
    bins = {}
    for impl in run.IMPL:
        if impl == "rust":
            sp.run(["cargo", "build", "--example", "availability", "--manifest-path",
                    run.HERE / "Cargo.toml", "--target-dir", DEST, "--offline", "--locked",
                    "--release", "-j2"], check=True,
                   env=dict(os.environ, RUSTFLAGS="-C target-cpu=native"))
            bins[impl] = DEST / "release/examples/availability"
        else:
            bins[impl] = DEST / impl
            extra = []
            if impl in ("dev5", "dev6"):
                extra += ["-DTEP", run.WORK / f"{impl}-host.o"]
            cc = "gcc" if impl == "gcc" else "clang"
            sp.run([cc, "-O3", "-march=native", "-Wall", "-Werror", run.HERE / "availability.c",
                    *extra, "-Wl,--gc-sections", "-pthread", "-lm", "-ldl", "-o", bins[impl]],
                   check=True)
    return bins


def main():
    if OUT.exists():
        raise ValueError("supply a fresh output")
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        bins = build()
        cpu = run.topology()[0]
        os.sched_setaffinity(0, [cpu])
        rng = random.Random(SEED)
        result = dict(n=N, seed=SEED, cpu=cpu, trials=run.ROUNDS, capacity=64, samples=[])
        result["sha256"] = {k: hashlib.sha256(b.read_bytes()).hexdigest() for k, b in bins.items()}
        for i in range(run.ROUNDS):
            for mode in rng.sample(["empty", "full"], 2):
                values = {}
                for k in rng.sample(run.IMPL, len(run.IMPL)):
                    cmd = [bins[k], str(int(mode == "full")), str(N), str(SEED + i)]
                    values[k] = int(sp.check_output(cmd, timeout=5))
                    assert values[k] > 0
                result["samples"].append(dict(mode=mode, trial=i, ns=values))
        OUT.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
