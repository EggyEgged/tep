"""Run before edits. Inputs are generated independently of both compilers."""
import json
from pathlib import Path
import random
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
import library
from build import HERE, build
from measure import ORDER, SEED, kernel, launch, stats

dest = Path(sys.argv[1]).resolve()
compiler = Path(sys.argv[2]).resolve()
probe = Path(sys.argv[3]).resolve()
reference = Path(sys.argv[4]).resolve()
inputs = dest.parent / "inputs"
dest.mkdir(parents=True)
subprocess.run([sys.executable, HERE.parent / "datasets/generate.py", inputs], check=True)
build(dest, "library", "tep08", compiler, reference, "portable")
subprocess.run(["clang", "-O2", HERE / "launch.c", "-o", dest / "launch"], check=True)
sampler = Path(__file__).with_name("sample.py")
rng = random.Random(ORDER)
data = dict(compiler={}, kernels=[])
for n in [64, 128, 256, 512, 1024]:
    src = inputs / f"wide{n}.tep"
    command = [compiler, "check", src]
    trials = [launch(dest / "launch", command, dest)[:2] for _ in range(22)][2:]
    phases = subprocess.check_output([probe, src, "lex", "parse", "resolve", "check",
                                      "ownership", "llvm"], text=True)
    data["compiler"][n] = dict(ns=[t for t, _ in trials], peak_kib=[p for _, p in trials],
                               probe=phases)
    print(n, stats([t for t, _ in trials])["median"], phases, flush=True)
for which in [0, 1, 3, 4, 5, 21, 22, 23, 24, 28, 29]:
    case = library.CASES[which]
    row = kernel(dest / "launch", library, case, case[2], "portable",
                 {"tep08": dest}, rng, 20, 5)
    data["kernels"].append(row)
    r = row["results"]["tep08"]
    print(case[0], r["stats"]["median"], r["allocations"], r.get("perf_status"), flush=True)
(dest / "baseline.json").write_text(json.dumps(data, indent=2))
for name, command, count in [
    ("wide", [compiler, "check", inputs / "wide1024.tep"], 10),
    ("library", [compiler, "check", "--lib", Path(__file__).resolve().parents[1] /
                  "tep/library.tep"], 12),
    *[(library.CASES[i][0], [dest / "bench", i, n, SEED, library.expected(i, n, SEED),
                              reps], 2)
      for i, n, reps in [(0, 8192, 9000), (3, 1024, 16000), (24, 1024, 6000),
                         (28, 256, 25000)]]]:
    with (dest / f"{name}.json").open("w") as out:
        subprocess.run([sys.executable, sampler, "--runs", str(count), *map(str, command)],
                       check=True, stdout=out)
