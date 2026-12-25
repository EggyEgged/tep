"""Linux x86-64, prepared inputs, warm L1 and larger-than-LLC widened sums."""
import argparse
import ctypes as ct
import fcntl
import gzip
import json
import math
import os
from pathlib import Path
import random
import struct
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "harness"))
from build import ROOT, digest
from measure import ORDER, ordered, stats


def edge_cases(lib):
    i32, f64 = ct.c_int32, ct.c_double
    c_sum = lib.wide_sum
    c_sum.argtypes, c_sum.restype = [ct.POINTER(i32), ct.c_size_t, ct.c_int64], ct.c_int64
    dot = lib.ordered_dot
    dot.argtypes, dot.restype = [ct.POINTER(f64), ct.POINTER(f64), ct.c_size_t], f64
    rng = random.Random(ORDER)
    numbers = [0., -0., math.inf, -math.inf, math.nan, 5e-324, 1e308, -1e308, 1., -1.]
    for n in [*range(34), *[rng.randrange(16385) for _ in range(72)]]:
        values = [rng.randint(-2**31, 2**31 - 1) for _ in range(n)]
        start = rng.randrange(-2**50, 2**50)
        if c_sum((i32 * max(n, 1))(*values), n, start) != start + sum(values):
            raise ValueError("integer mismatch")
        xs = [rng.choice(numbers) if n < 34 else rng.uniform(-1., 1.) for _ in range(n + 3)]
        data = (f64 * len(xs))(*xs)
        for step in [0, 1, 3]:
            expected = 0.
            for i in range(n):
                expected += xs[i] * xs[i + step]
            result = dot(data, ct.cast(ct.byref(data, step * 8), ct.POINTER(f64)), n)
            if not (math.isnan(expected) and math.isnan(result)) and (
                    struct.pack("d", expected) != struct.pack("d", result)):
                raise ValueError((n, step, result, expected))


def run(work):
    work.mkdir(parents=True)
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(ORDER)
    binaries, data = {}, dict(checks={}, rows=[], seed=ORDER, cpu=args.cpu)
    driver = work / "driver.o"
    sp.run(["clang", "-O3", "-Wall", "-Werror", "-c", HERE / "driver.c", "-o", driver], check=True)
    for mode in ("portable", "native"):
        flags = ["-O3", "-ffp-contract=off", "-fPIC"]
        if mode == "native":
            flags.append("-march=native")
        for name in ["dev2", "dev3", "clang", "gcc", "rust"]:
            path = work / f"{mode}-{name}"
            obj = path.with_suffix(".o")
            host = []
            if name.startswith("dev"):
                tep = args.baseline if name == "dev2" else args.candidate
                ir = path.with_suffix(".ll")
                with ir.open("wb") as out:
                    sp.run([tep, "build", HERE / "sum.tep", "--lib", "--release", "--emit", "ir"],
                           check=True, stdout=out)
                sp.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
                sp.run(["clang", *flags, "-c", ir, "-o", obj], check=True)
                host = [args.runs / (args.controls if name == "dev2" else args.main)
                        / (mode + "-compute") / ("dev2" if name == "dev2" else "tep") / "host.o"]
                so = path.with_suffix(".so")
                # The ABI probes only need the hosted panic path. Build PIC for ctypes.
                runtime = args.baseline.parent if name == "dev2" else ROOT
                sp.run(["clang", *flags, "-shared", obj, runtime / "runtime/host.c",
                        "-lm", "-pthread", "-ldl", "-o", so], check=True)
                edge_cases(ct.CDLL(str(so)))
                data["checks"][path.name] = dict(driver=digest(tep), integer=106, ordered_dot=318)
            elif name == "rust":
                sp.run(["rustc", "--edition=2024", "--crate-type=lib", "--emit=obj", "-O",
                        "-Cpanic=abort", *(["-Ctarget-cpu=native"] if mode == "native" else []),
                        HERE / "sum.rs", "-o", obj], check=True)
            else:
                sp.run([name, *flags, "-c", HERE / "sum.c", "-o", obj], check=True)
            sp.run(["clang", driver, obj, *host, "-Wl,--gc-sections", "-lm", "-pthread", "-ldl",
                    "-o", path], check=True)
            binaries[name] = path
        for n in [4096, 8192, 16384, 2**24]:
            reps = max(1, 2**23 // n)
            rounds = 20 if n == 2**24 else 60
            results = {k: dict(ns=[], init_ns=[]) for k in binaries}
            inputs = [(rng.randrange(16), rng.randrange(2**32)) for _ in range(rounds)]
            sums = {}
            for i, name in ordered(binaries, rounds, rng):
                ns, init, answer = map(int, sp.check_output(
                    [binaries[name], str(n), str(reps), *map(str, inputs[i])]).split())
                if sums.setdefault(i, answer) != answer:
                    raise ValueError("different datasets")
                results[name]["ns"].append(ns / reps)
                results[name]["init_ns"].append(init)
            for r in results.values():
                r["stats"] = stats(r["ns"])
            print(mode, n, {k: round(r["stats"]["median"]) for k, r in results.items()}, flush=True)
            data["rows"].append(dict(profile=mode, n=n, reps=reps, inputs=inputs, sums=sums, results=results))
    (work / "reduction.json.gz").write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--runs", type=Path, default=ROOT / "target/v09/runs")
    parser.add_argument("--controls", default="dev3-controls2")
    parser.add_argument("--main", default="dev3-main")
    parser.add_argument("--cpu", type=int, default=4)
    parser.add_argument("--baseline", type=Path, default=ROOT / "target/dev3/dev2/tep")
    parser.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    args = parser.parse_args()
    with (args.runs.parent / ".timing").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(args.work.resolve())
