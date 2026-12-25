"""Compare isolated, retained intermediate binaries using the regular trial runner."""
import argparse
import json
from pathlib import Path
import random
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
import library
from build import ROOT, SUITE, digest
from measure import ORDER, finish, kernel, launch, ordered, verify

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("directory", type=Path)
p.add_argument("binaries", nargs="+", type=Path)
p.add_argument("--cases", nargs="+")
p.add_argument("--trials", type=int, default=20)
args = p.parse_args()
dest = args.directory.resolve()
rng = random.Random(ORDER)
bins = {path.name: path.resolve() for path in args.binaries}
rows = []
if args.cases:
    cases = [case for case in library.CASES if case[0] in args.cases]
    if len(cases) != len(args.cases):
        p.error("unknown case")
    verify(library, cases, bins, 8)
    for case in cases:
        rows.append(kernel(dest / "launch", library, case, case[2], "portable", bins, rng,
                           args.trials, 6))
else:
    for name, n, cmd in [
            ("wide", 1024, [dest.parent / "inputs/wide1024.tep"]),
            ("library", 1, ["--lib", SUITE / "tep/library.tep"]),
            ("hello", 1, [ROOT / "examples/hello.tep"])]:
        results = {k: dict(ns=[], peak_kib=[]) for k in bins}
        for i, key in ordered(bins, args.trials + 2, rng):
            ns, peak, _ = launch(dest / "launch", [bins[key], "check", *cmd], dest)
            if i >= 2:
                results[key]["ns"].append(ns)
                results[key]["peak_kib"].append(peak)
        rows.append(finish(dict(name=name, n=n, results=results)))
for row in rows:
    print(row["name"], {k: round(v["stats"]["median"]) for k, v in row["results"].items()}, file=sys.stderr)
print(json.dumps(dict(binaries={k: digest(v / "bench" if args.cases else v)
                                for k, v in bins.items()}, rows=rows)))
