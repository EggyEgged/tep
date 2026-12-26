"""Replay the supplemental binaries in separate, equal-work RSS trials."""
import argparse
import fcntl
import gzip
import json
import os
import random

import retention
from study import ROOT, ORDER, SEED, DRIVERS, digest, rss
from measure import launch, ordered
import apps

START = {
    'startup_empty': (['./empty'], b''),
    'startup_args': (['./args', 'one', 'two', 'three'], b'17\n'),
    'freestanding_trace': (['./image'], b''),
}


def replay(dest, row, rng):
    name, n, profile = row['name'], row['n'], row['profile']
    results = row['results']
    work = dest / profile
    if row['group'] == 'retention':
        bins = {k: dest / (profile + '-retention') / k for k in results}
        case = next(c[1] for c in retention.CASES if c[0] == name)
        row['rss_order'] = rss(dest / 'launch', bins, results, (case, n, SEED, row['checksum']), rng)
        return
    if row['group'] == 'apps':
        scale = n // (256 if name in ('calc', 'jsonfmt') else 2048)
        folder = work / f'{name}-{scale}'
        size, args, stdin, expected = apps._fixture(name, folder, scale)
        assert size == n
        programs = {k: work / k / name / name if k in DRIVERS else work / f'{k}-{name}'
                    for k in results}
    else:
        args, expected = START[name]
        stdin = []
        programs = {k: dest / 'startup' / k / args[0] for k in results}
    for k, exe in programs.items():
        assert digest(exe) == results[k]['sha256']
    row['rss_order'] = []
    for _, k in ordered(results, 20, rng):
        row['rss_order'].append(k)
        if row['group'] == 'apps':
            cmd, cwd = [programs[k], *args], folder
        else:
            cmd, cwd = args, programs[k].parent
        _, peak, _ = launch(dest / 'start', cmd, cwd, *stdin, expected=expected)
        results[k].setdefault('rss_kib', []).append(peak)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    args = p.parse_args()
    rng = random.Random(ORDER + 1)
    for mode in ['cache', 'apps']:
        dest = ROOT / 'target/dev4' / args.id / ('extra-' + mode)
        data = json.loads(gzip.decompress((dest / 'raw.json.gz').read_bytes()))
        os.sched_setaffinity(0, [data['metadata']['cpu']])
        for row in data['rows']:
            if mode == 'cache':
                for k in row['results']:
                    path = dest / (row['profile'] + '-retention') / k / 'bench'
                    assert digest(path) == data['builds'][f"{row['profile']}/retention/{k}"]['sha256']
            replay(dest, row, rng)
            print(row['profile'], row['name'], row['n'], flush=True)
        (dest / 'complete.json.gz').write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == '__main__':
    with (ROOT / 'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main()
