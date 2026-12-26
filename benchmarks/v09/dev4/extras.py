"""Run extra workloads separately from the historical kernel scoreboard."""
import argparse
import fcntl
import gzip
import json
import os
import random
import subprocess as sp

import retention
from study import (ROOT, BASE, DRIVERS, LANGS, ORDER, SEED, PROFILES, HERE, kernel,
                   census, compile_checked, heap_link, verify)
from measure import launch, ordered
from build import sizes
import apps
import deployment


def cache(dest, args, data, rng):
    for profile in PROFILES:
        bins = {}
        for lang in LANGS:
            folder = dest / f'{profile}-retention' / lang
            root = BASE if lang == 'dev3' else ROOT
            data['builds'][f'{profile}/retention/{lang}'] = compile_checked(
                dest, 'retention', lang, DRIVERS.get(lang), root, profile)
            heap_link(folder, 'retention', lang)
            bins[lang] = folder
        data['checks'][profile] = verify(retention, retention.CASES, bins, 4)
        for case in retention.CASES:
            for scale in (1, 2, 4):
                n = case[2] * scale
                row = kernel(dest / 'launch', retention, case, n, profile, bins, rng, args)
                for lang, path in bins.items():
                    result = row['results'][lang]
                    # Repeat the entire workload without tearing down the process.
                    result['snapshots'] = {r: census(path, case[1], n, SEED, row['checksum'], r)
                                           for r in (1, 8, 32)}
                data['rows'].append(row)
                print(profile, case[0], n, flush=True)


def applications(dest, args, data, rng):
    # Real application processes, including the allocator and loader.
    launcher = dest / 'start'
    sp.run(['clang', '-O2', HERE.parent / 'harness/launch.c', '-o', launcher], check=True)
    for profile in PROFILES:
        work = dest / profile
        work.mkdir()
        roots = dict(tep=ROOT, dev3=BASE)
        native = profile == 'native'
        for name in ('csvstats', 'jsonfmt', 'wordfreq', 'calc'):
            programs = apps._tep(ROOT, work, DRIVERS, native, roots, name)
            programs.update(apps._controls(ROOT, work, native, name))
            apps._errors(name, work, programs)
            # Include larger shuffled documents, up to the JSON reader's node limit.
            for scale in (1, 4, 16):
                folder = work / f'{name}-{scale}'
                folder.mkdir()
                n, argv, stdin, expected = apps._fixture(name, folder, scale)
                results = {lang: dict(ns=[], peak_kib=[], **sizes(exe)) for lang, exe in programs.items()}
                for i, lang in ordered(programs, args.trials + 2, rng):
                    ns, peak, _ = launch(launcher, [programs[lang], *argv], folder, *stdin, expected=expected)
                    if i >= 2:
                        results[lang]['ns'].append(ns)
                        results[lang]['peak_kib'].append(peak)
                data['rows'].append(dict(profile=profile, group='apps', name=name, n=n, results=results))
                print(profile, name, n, flush=True)
    args.reference = str(BASE)
    args.sizes = []
    deployment.run_deployment(launcher, dest / 'startup', DRIVERS, rng, args, data)
    for row in data['rows']:
        row.pop('comparisons', None)  # Use dev.4 labels for this pair of drivers.


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('mode', choices=['cache', 'apps'])
    p.add_argument('--id', default='main')
    p.add_argument('--trials', type=int, default=20)
    p.add_argument('--batch-ms', type=float, default=2)
    p.add_argument('--cpu', type=int, default=4)
    args = p.parse_args()
    dest = ROOT / 'target/dev4' / args.id / ('extra-' + args.mode)
    dest.mkdir()
    os.sched_setaffinity(0, [args.cpu])
    os.environ.update(XDG_CACHE_HOME=str(dest / 'cache'), TEP_HOME=str(dest / 'home'))
    rng = random.Random(ORDER)
    data = dict(builds={}, checks={}, metadata=vars(args).copy(), rows=[])
    with (ROOT / 'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if args.mode == 'cache':
            sp.run(['clang', '-O2', HERE.parent / 'dev3/launch.c', '-o', dest / 'launch'], check=True)
            cache(dest, args, data, rng)
        else:
            applications(dest, args, data, rng)
    (dest / 'raw.json.gz').write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == '__main__':
    main()
