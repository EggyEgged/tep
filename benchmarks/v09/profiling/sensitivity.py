"""Change the seed per round and use equal repetitions to test predictor sensitivity."""
import argparse
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
import compute
import library
from measure import finish, launch, ordered
from build import ROOT

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("portable", type=Path)
p.add_argument("--id", required=True)
p.add_argument("--trials", default=60, type=int)
args = p.parse_args()
source = args.portable.resolve()
runs = ROOT / "target/v09/runs"
if not args.id or Path(args.id).name != args.id or args.trials < 1:
    p.error("invalid id or trial count")
lock = (runs.parent / ".timing").open("w")
fcntl.flock(lock, fcntl.LOCK_EX)
dest = runs / args.id
dest.mkdir()
prior = json.loads((source / "raw.json").read_text())
metadata = prior["metadata"]
metadata["source_run"] = metadata["args"]["id"]
metadata["args"] = dict(id=args.id, trials=args.trials, cpu=metadata["args"]["cpus"][0])
metadata["seed"] = "independent uniform 1 to 65535 per round, generator 90210"
metadata["source_utc"] = metadata.pop("utc")
metadata["utc"] = datetime.now(timezone.utc).isoformat()
os.sched_setaffinity(0, [metadata["args"]["cpu"]])
rng = random.Random(metadata["order_seed"])
seeds = random.Random(90210)
data = dict(metadata=metadata, rows=[], builds=prior["builds"])
for group, index in ((compute, 11), (library, 10), (library, 26)):
    name, which, base, category = group.CASES[index]
    for scale in (1, 2, 4):
        n = base * scale
        reps = (256 if index == 26 else 128) // scale
        folder = source / ("portable-" + group.__name__)
        results = {k: dict(ns=[], cold_ns=[], wall_ns=[], peak_kib=[], reps=reps, counters=[])
                   for k in ("tep", "tep08", "clang", "gcc", "rust")}
        inputs = []
        for i, lang in ordered(results, args.trials, rng):
            if i == len(inputs):
                seed = seeds.randint(1, 65535)
                inputs.append([seed, group.expected(which, n, seed)])
            path = folder / lang
            cmd = [path / "bench", which, n, *inputs[i], reps]
            wall, peak, out = launch(source / "launch", cmd, path, expected=None)
            elapsed, first, *events = map(int, out.split())
            r = results[lang]
            r["ns"].append(elapsed / reps)
            r["cold_ns"].append(first)
            r["wall_ns"].append(wall)
            r["peak_kib"].append(peak)
            if len(events) == 4:
                r["counters"].append([x/reps for x in events])
            else:
                r["perf_status"] = events[0]
        data["rows"].append(finish(dict(name=name, n=n, category=category,
            profile="portable", group=group.__name__, inputs=inputs, results=results)))
        print(name, n, data["rows"][-1]["comparisons"]["previous"], flush=True)
(dest / "raw.json").write_text(json.dumps(data))
