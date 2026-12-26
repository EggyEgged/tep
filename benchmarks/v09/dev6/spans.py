"""Replay line-read implementation steps with the fixed, checksummed systems driver."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import random
import statistics
import subprocess as sp

from matrix import HERE, LAB, ROOT, digest
from measure import ordered, stats

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('steps', nargs='+', help='name=path to a systems build (bench + alloc)')
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
bins = {k: Path(v).resolve() for k, v in (x.split('=', 1) for x in args.steps)}
rng = random.Random(430264)
result = dict(links={k: digest(v/'bench') for k, v in bins.items()}, rows=[], traces={})
with (LAB/'measure.lock').open('a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [4])
    for n in (4096, 8192, 16384):
        params = list(map(str, (12, n, 913, 928*n)))
        samples = {k: [] for k in bins}
        reps = 262144 // n
        order = list(ordered(bins, 20, rng))
        for _, k in order:
            line = sp.check_output([bins[k]/'bench', *params, str(reps)])
            samples[k].append([int(x)/reps for x in line.split()])
        census = {k: list(map(int, sp.check_output([b/'alloc', *params, '1']).split()))
                  for k, b in bins.items()}
        summary = {k: stats([s[0] for s in ss]) for k, ss in samples.items()}
        result['rows'].append(dict(n=n, samples=samples, order=order, census=census, summary=summary))
        print(n, {k: (round(v['median']/1e3, 2), census[k]) for k, v in summary.items()}, flush=True)
    for k, folder in bins.items():
        if k in ('rust', 'clang', 'gcc'):
            continue
        trace = sp.check_output(['python3', HERE.parent/'profiling/sample.py', '--runs', '1',
                                 folder/'bench', *params, '500'])
        result['traces'][k] = json.loads(trace)
        print(k, result['traces'][k]['counts'], flush=True)
args.output.write_text(json.dumps(result, indent=2) + '\n')
