"""Portable binaries on distinct physical cores and a separate TCMalloc run."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
import statistics as st

from matrix import GROUPS, LANGS, ORDER, ROOT, digest
from measure import ordered, launch

CASES = {'hashset', 'hashmap_lookup', 'binary_heap', 'csv_roundtrip', 'json_roundtrip',
         'string_replace', 'future_poll', 'async_spawn_yield', 'cancel_child', 'heap_churn',
         'sort_dedup', 'format_interpolate', 'integer_parse', 'float_parse', 'utf8_validate', 'string_find',
         'string_split', 'string_build', 'hashmap_remove', 'deque'}


def run(dest, cpus, rounds, allocator):
    launcher = dest / 'single'
    sp.run(['clang', '-O2', ROOT / 'benchmarks/v09/harness/launch.c', '-o', launcher], check=True)
    rng = random.Random(ORDER)
    results = dict(rows=[], order_seed=ORDER, cpus=cpus, rounds=rounds)
    if allocator:
        results.update(allocator=str(allocator), sha256=digest(allocator))
    for module in GROUPS:
        folder = dest / f'portable-{module.__name__}'
        for name, which, base, _ in module.CASES:
            if name not in CASES:
                continue
            n = 2 * base
            seeds = [rng.randrange(1, 65536) for _ in range(rounds)]
            checks = [module.expected(which, n, seed) for seed in seeds]
            settings = [(cpu, 'glibc') for cpu in cpus]
            if allocator:
                settings.append((cpus[0], 'tcmalloc'))
            for cpu, libc in settings:
                os.sched_setaffinity(0, [cpu])
                row = dict(cpu=cpu, allocator=libc, name=name, n=n, seeds=seeds, results={})
                if libc == 'glibc':
                    os.environ.pop('LD_PRELOAD', None)
                else:
                    os.environ['LD_PRELOAD'] = str(allocator)
                for i, lang in ordered(LANGS, rounds, rng):
                    sample = row['results'].setdefault(lang, dict(ns=[], peak_kib=[], events=[]))
                    cmd = ['./bench', which, n, seeds[i], checks[i], 16]
                    wall, peak, output = launch(launcher, cmd, folder / lang, expected=None)
                    ns, _, *events = map(int, output.split())
                    sample['ns'].append(ns / 16)
                    sample['peak_kib'].append(peak)
                    if len(events) == 4:
                        sample['events'].append([value / 16 for value in events])
                results['rows'].append(row)
                print(cpu, libc, name, *[round(st.median(row['results'][l]['ns'])) for l in LANGS], flush=True)
    with (dest / 'sensitivity.json.gz').open('xb') as f:
        f.write(gzip.compress(json.dumps(results).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    p.add_argument('--cpus', nargs='+', type=int, default=[4, 10])
    p.add_argument('--trials', type=int, default=24)
    p.add_argument('--tcmalloc', type=Path)
    args = p.parse_args()
    with (ROOT / 'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(ROOT / 'target/dev5' / args.id, args.cpus, args.trials, args.tcmalloc)
