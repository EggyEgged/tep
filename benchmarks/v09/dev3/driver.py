"""Check a release driver's direct DWARF objects and compare with exported IR."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
import tempfile

from prepare import ROOT, SUITE, GROUPS, digest, verify
from build import WRAP
from measure import ORDER, stats
from publish import interval
from sweep import kernel


def run(args):
    work = args.work.resolve()
    work.mkdir(parents=True)
    tep = args.tep.resolve()
    main, controls = args.main.resolve(), args.controls.resolve()
    rng = random.Random(ORDER)
    study = argparse.Namespace(trials=60, batch_ms=2)
    data = dict(driver=digest(tep), order_seed=ORDER, cpus=args.cpus, groups={}, rows=[],
                trials=study.trials, batch_ms=study.batch_ms)
    for profile in ("portable", "native"):
        for group in GROUPS:
            name = group.__name__
            key = f"{profile}-{name}"
            os.sched_setaffinity(0, args.cpus if name == "systems" else args.cpus[:1])
            original = main / key / "tep"
            out = work / key
            out.mkdir()
            cmd = [tep, "build", SUITE / "tep" / (name + ".tep"), "--lib", "--release"]
            ir = sp.check_output([*cmd, "--emit", "ir"])
            if ir != (original / "kernel.ll").read_bytes():
                raise ValueError(f"{key} IR differs from the measured input")
            if profile == "native":
                cmd.extend(["--target-cpu", "native"])
            obj = out / "kernel.o"
            sp.run([*cmd, "--emit", "obj", "-o", obj], check=True)
            with (out / "dwarf.log").open("wb") as log:
                sp.run(["llvm-dwarfdump", "--verify", obj], check=True, stdout=log)
            if b".debug_line" not in sp.check_output(["llvm-readobj", "--sections", obj]):
                raise ValueError(f"{key} missing line table")
            libs = ["-lsqlite3"] if name == "systems" else []
            for exe, driver, extra in (("bench", "driver.o", []), ("alloc", "count.o", [WRAP])):
                sp.run(["clang", "-Wl,--gc-sections", original / driver, obj, original / "host.o",
                        *extra, *libs, "-pthread", "-ldl", "-lm", "-o", out / exe], check=True)
            checks = verify(group, group.CASES, {"tep": out}, 4)
            data["groups"][key] = dict(checks=checks, ir=digest(original / "kernel.ll"),
                                       obj=digest(obj), direct=digest(out / "bench"),
                                       exported=digest(original / "bench"))
            print(key, checks, flush=True)
            bins = dict(tep=out, exported=original)
            bins.update({k: controls / key / k for k in ("dev2", "gcc", "clang", "rust")})
            for case in group.CASES:
                if case[0] not in {"vector_add", "dot_product", "matrix_multiply", "integer_reduction",
                                   "binary_search", "utf8_validate", "vec_owned", "binary_heap"}:
                    continue
                row = kernel(main / "launch", group, case, case[2], profile, bins, rng, study)
                for result in row["results"].values():
                    if len(result["ns"]) != study.trials:
                        raise ValueError("incomplete trials")
                    result["stats"] = stats(result["ns"])
                    result["interval"] = interval(result["ns"])
                data["rows"].append(row)
                print(profile, case[0], [round(r["stats"]["median"]) for r in row["results"].values()],
                      flush=True)
    if len(data["rows"]) != 16 or sum(g["checks"] for g in data["groups"].values()) != 2064:
        raise ValueError("incomplete study")
    if data["driver"] != digest(tep):
        raise ValueError("driver changed")
    (work / "driver.json.gz").write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("controls", "main", "work"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--tep", type=Path, default=ROOT / "target/release/tep")
    parser.add_argument("--cpus", type=int, nargs="+", default=[4, 0, 2, 6])
    args = parser.parse_args()
    with (ROOT / "target/v09/.timing").open("a") as lock, tempfile.TemporaryDirectory() as home:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.environ.update(TEP_HOME=home, XDG_CACHE_HOME=home)
        run(args)
