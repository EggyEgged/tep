"""Check whether the observed peak gap for the two-worker reduction is repeatable."""
import argparse
import fcntl
import json
import os
import random

from study import ROOT, ORDER, SEED, systems, census
from measure import ordered

rng = random.Random(ORDER)
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--id', default='main')
paths = ROOT / 'target/dev4' / p.parse_args().id / 'native-systems'
samples = {'dev3': [], 'tep': []}
with (ROOT / 'target/v09/.timing').open('a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [4, 0, 2, 6])
    for _, lang in ordered(samples, 100, rng):
        samples[lang].append(census(paths / lang, 7, 65536, SEED, systems.expected(7, 65536, SEED)))
print(json.dumps(samples))
