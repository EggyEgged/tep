"""Retest the isolated ownership phase regression across widths and cores."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
import sys
import tempfile

from matrix import HERE, LAB, ROOT, ORDER, digest
from measure import ordered, stats
sys.path.insert(0, str(HERE.parent/'datasets'))
from generate import wide


def main(args):
    rng = random.Random(ORDER + 15)
    probes = dict(dev4=args.baseline_probe, tep=args.candidate_probe)
    result = dict(probes={k: digest(p) for k, p in probes.items()}, rows=[], order_seed=ORDER+15)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/'wide.tep'
        for cpu in args.cpus:
            os.sched_setaffinity(0, [cpu])
            for width in (256, 512, 1024):
                path.write_text(wide(width))
                order = list(ordered(probes, 42, rng))
                samples = {k: [] for k in probes}
                for i, lang in order:
                    _, ns, count = sp.check_output([probes[lang], path, 'ownership']).split()
                    if i >= 2:
                        samples[lang].append(int(ns)/int(count))
                summary = {k: stats(v) for k, v in samples.items()}
                result['rows'].append(dict(cpu=cpu, width=width, order=order, samples=samples, stats=summary))
                print(cpu, width, *(v['ci99'] for v in summary.values()), flush=True)
    (LAB/args.id/'ownership.json.gz').write_bytes(gzip.compress(json.dumps(result).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    p.add_argument('--cpus', type=int, nargs='+', default=[4, 10])
    p.add_argument('--baseline-probe', type=Path, default=ROOT/'target/dev4/probe/target/release/probe')
    p.add_argument('--candidate-probe', type=Path, default=LAB/'probe/target/release/probe')
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main(p.parse_args())
