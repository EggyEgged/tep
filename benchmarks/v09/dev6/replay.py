"""Independent no-counter timing on unused seeded inputs and a new driver layout."""
import argparse
import fcntl
import gzip
import json
import os
import random
import subprocess as sp

from matrix import GROUPS, LAB, HERE, ROOT, ORDER, LANGS, DRIVERS, checked_bins, digest
from sweep import schedule


def link(dest, bins, group, source):
    dest.mkdir(parents=True)
    sp.run(['clang', '-O3', '-DKERNEL=' + group, '-x', 'c', '-c', '-', '-o', dest/'clock.o'],
           input=source, check=True)
    results = {}
    for lang, folder in bins.items():
        objects = [folder/('kernel.a' if lang == 'rust' else 'kernel.o')]
        if lang in DRIVERS:
            objects.append(folder/'host.o')
        work = dest/lang
        work.mkdir()
        cc = 'gcc' if lang == 'gcc' else 'clang'
        sp.run([cc, '-Wl,--gc-sections', dest/'clock.o', *objects,
                *(['-lsqlite3'] if group == 'systems' else []), '-pthread', '-ldl', '-lm',
                '-o', work/'bench'], check=True)
        results[lang] = dict(sha256=digest(work/'bench'), objects=[digest(p) for p in objects])
    return results


def unused_seeds(dest, rng):
    # Respect the original 16-bit seed domain. Exclude all preflight seeds,
    # the primary run and all seeds used for relinking in the layout study.
    used = {913}
    for group in GROUPS:
        verify = random.Random(ORDER)
        for _, _, base, _ in group.CASES:
            used.update(verify.randint(1, 65535) for _ in range(8))
            for _ in range(4):
                verify.randint(0, base*4)
                used.add(verify.randint(1, 65535))
    for name in ('layouts',):
        with gzip.open(dest/(name + '.json.gz')) as f:
            for row in json.load(f)['rows']:
                used.update(row['seeds'])
    # Include previous independent replay seeds in the exclusion set.
    with gzip.open(HERE.parent/'results/linux-x64-dev5/replay.json.gz') as f:
        used.update(row['seed'] for row in json.load(f)['rows'])
    available = sorted(set(range(1, 65536)) - used)
    keys = [(case[0], case[2]*scale) for m in GROUPS for case in m.CASES for scale in (1, 2, 4)]
    return dict(zip(keys, rng.sample(available, len(keys)), strict=True))


def run(dest, rounds):
    with gzip.open(dest/'raw.json.gz') as stream:
        data = json.load(stream)
    cpus = data['metadata']['args']['cpus']
    root = dest/'replay'
    source = (HERE.parent/'harness/driver.c').read_bytes()
    before = b'int leader = counters();'
    assert source.count(before) == 1
    source = source.replace(before, b'int leader = -1;')
    modules = {m.__name__: m for m in GROUPS}
    seeds = unused_seeds(dest, random.Random(ORDER + 619))
    rng = random.Random(ORDER + 620)
    results = dict(rounds=rounds, cpus=cpus, builds={}, rows=[], seed=ORDER+619, order_seed=ORDER+620)
    for pos, row in enumerate(data['rows']):
        group, profile, n, name = (row[k] for k in ('group', 'profile', 'n', 'name'))
        group_id = f'{profile}-{group}'
        path = root/group_id
        if group_id not in results['builds']:
            bins = checked_bins(dest, data, profile, group)
            results['builds'][group_id] = link(path, bins, group, source)
        m = modules[group]
        os.sched_setaffinity(0, cpus if group == 'systems' else cpus[:1])
        which = next(case[1] for case in m.CASES if case[0] == name)
        seed = seeds[name, n]
        want = m.expected(which, n, seed)
        order = schedule(LANGS, rounds, rng)
        cmd = [dest/'launch', order, *map(str, (which, n, seed, want))]
        samples = {}
        for k in LANGS:
            reps = row['results'][k]['reps']
            cmd.extend([path/k, str(reps)])
            samples[k] = dict(ns=[], cold_ns=[], peak_kib=[], reps=reps)
        lines = sp.check_output(cmd, timeout=300).splitlines()
        for index, output, usage in zip(order, lines[::2], lines[1::2], strict=True):
            s = samples[LANGS[int(index)]]
            ns, cold, status = map(int, output.split())
            assert status == -1
            s['ns'].append(ns / s['reps'])
            s['cold_ns'].append(cold)
            s['peak_kib'].append(int(usage.split()[1]))
        results['rows'].append(dict(group=group, name=name, profile=profile, n=n, seed=seed,
                                    checksum=want, order=order, results=samples))
        if pos % 12 == 0:
            print(pos, profile, name, flush=True)
    (dest/'replay.json.gz').write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--id', default='main')
    parser.add_argument('--rounds', type=int, default=20)
    args = parser.parse_args()
    with (ROOT/'target/dev6/measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(LAB/args.id, args.rounds)
