"""Supplementary Linux driver experiment. Serialize via flock externally."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "benchmarks/v09/harness"))
from measure import launch, ordered, stats

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("drivers", type=Path, nargs="+")
    p.add_argument("--trials", type=int, default=20)
    p.add_argument("--cpu", type=int, default=4)
    args = p.parse_args()
    os.sched_setaffinity(0, {args.cpu})
    rng = random.Random(913)
    drivers = {path.name: path.resolve() for path in args.drivers}
    if len(drivers) != len(args.drivers):
        p.error("use distinct driver basenames")
    rows = {}
    def record(case, tool, i, command, expected=b""):
        ns, rss, _ = launch(launcher, command, root, expected=expected)
        if i >= 2:
            row = rows.setdefault(case, {}).setdefault(tool, {"ns": [], "peak_kib": []})
            row["ns"].append(ns)
            row["peak_kib"].append(rss)

    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        launcher = root / "launch"
        subprocess.run(["gcc", "-O2", ROOT / "benchmarks/v09/harness/launch.c",
                        "-o", launcher], check=True)
        os.environ.update(TEP_HOME=str(root / "home"), XDG_CACHE_HOME=str(root / "cache"))
        hello = ROOT / "examples/hello.tep"
        src = root / "hello.tep"
        src.write_bytes(hello.read_bytes())
        for i, name in ordered(drivers, args.trials + 2, rng):
            compiler = drivers[name]
            output = root / f"hello-{name}-{i}"
            src.write_bytes(hello.read_bytes())
            cmd = [compiler, "build", src, "--release", "-o", output]
            for case in ("fresh", "unchanged", "trivia", "private"):
                if case == "trivia":
                    src.write_text(src.read_text() + "# trailing comment\n")
                if case == "private":
                    src.write_text(src.read_text().replace("world", "edit"))
                record(case, name, i, cmd)
                answer = b"Hello, edit!\n" if case == "private" else b"Hello, world!\n"
                assert subprocess.check_output([output]) == answer
                if case == "fresh":
                    clean = output.read_bytes()
                elif case != "private":
                    assert output.read_bytes() == clean

        driver = next(iter(drivers.values()))
        ir = subprocess.check_output([driver, "build", hello, "--emit", "ir", "--release"])
        (root / "hello.ll").write_bytes(ir)
        cc = ["clang", "-target", "x86_64-pc-linux-gnu", "-x", "ir",
              "-ffunction-sections", "-fdata-sections", "-fPIC", "-O3", "hello.ll"]
        main_argv = ["-Wl,--gc-sections", "runtime.o", "-pthread", "-lm", "-ldl",
                     "-o", "hello"]
        subprocess.run(["clang", "-std=c17", "-O2", "-ffunction-sections", "-fdata-sections",
                        "-fPIC", "-pthread", "-c", ROOT / "runtime/host.c", "-o", "runtime.o"],
                       cwd=root, check=True)
        controls = {"object": cc + ["-c", "-o", "hello.o"],
                    "dce": ["opt", "-passes=globaldce", "hello.ll", "-o", "live.bc"],
                    "version": ["clang", "--version"]}
        subprocess.run(controls["object"], cwd=root, check=True)
        variants = {"clang": ["clang", "-target", "x86_64-pc-linux-gnu", "hello.o"],
                    "gcc": ["gcc", "hello.o"], "lld": ["clang", "-fuse-ld=lld", "hello.o"],
                    "fused": cc + ["-x", "none"],
                    "integrated": cc + ["-fintegrated-cc1", "-x", "none"]}
        controls.update({name: command + main_argv for name, command in variants.items()})
        digests = {}
        for i, name in ordered(controls, args.trials + 2, rng):
            record("controls", name, i, controls[name], None if name == "version" else b"")
            if name in variants:
                path = root / "hello"
                assert subprocess.check_output([path]) == b"Hello, world!\n"
                digests[name] = hashlib.sha256(path.read_bytes()).hexdigest()
    for case, tools in rows.items():
        for name, row in tools.items():
            row["stats"] = stats(row["ns"])
            print(case, name, round(row["stats"]["median"]/1e6, 3),
                  round(statistics.median(row["peak_kib"])))
    with args.dest.open("x") as fp:
        json.dump({"seed": 913, "cpu": args.cpu, "warmup": 2, "rows": rows,
                   "driver_sha256": {k: hashlib.sha256(v.read_bytes()).hexdigest()
                                     for k, v in drivers.items()},
                   "exe_sha256": digests, "controls": controls}, fp, indent=2)

if __name__ == "__main__":
    main()
