"""Process, long-lived cache and mixed-input tests, kept outside the 516 rows."""
import argparse
import fcntl
import gzip
from hashlib import sha256
import json
import os
import random
import shutil
import subprocess as sp

from matrix import (DRIVERS, HERE, LAB, ROOT, ROOTS, PROFILES, ORDER, SEED, census, compile_checked,
                    digest, heap_link, kernel, rss, verify)
from build import sizes
from measure import launch, ordered
import apps
import deployment
from extra_rss import START
import retention

LANGS = ('tep', 'dev4', 'gcc', 'clang', 'rust')
PAIR = {k: DRIVERS[k] for k in LANGS[:2]}


def cache(dest, args, data, rng):
    launch_path = dest/'launch'
    sp.run(['clang', '-O2', HERE.parent/'dev3/launch.c', '-o', launch_path], check=True)
    for profile in PROFILES:
        bins = {k: dest/f'{profile}-retention'/k for k in LANGS}
        for k, folder in bins.items():
            data['builds'][f'{profile}/retention/{k}'] = compile_checked(
                dest, 'retention', k, PAIR.get(k), ROOTS.get(k), profile)
            heap_link(folder, 'retention', k)
        data['checks'][profile] = verify(retention, retention.CASES, bins, 4)
        for case in retention.CASES:
            for scale in (1, 2, 4):
                n = case[2]*scale
                row = kernel(launch_path, retention, case, n, profile, bins, rng, args)
                params = case[1], n, SEED, row['checksum']
                row['rss_order'] = rss(launch_path, bins, row['results'], params, rng)
                for lang, path in bins.items():
                    row['results'][lang]['snapshots'] = {
                        r: census(path, *params, r) for r in (1, 8, 32)}
                data['rows'].append(row)
                print(profile, case[0], n, flush=True)


def workloads(work, native):
    # copytree preserves read-only permissions. Only the throwaway project
    # directory needs write access for compiler output and temporary files.
    baseline = work/'dev4-projects'
    for name in ('csvstats', 'jsonfmt', 'wordfreq', 'calc'):
        project = baseline/'examples/apps'/name
        shutil.copytree(ROOTS['dev4']/'examples/apps'/name, project,
                        ignore=shutil.ignore_patterns('build', '__pycache__'))
        project.chmod(project.stat().st_mode | 0o200)
        programs = {}
        for k, compiler in PAIR.items():
            # The idiomatic examples now use new library APIs. Build the
            # frozen package at its own revision as well as its own driver.
            source = baseline if k == 'dev4' else ROOT
            programs.update(apps._tep(source, work, {k: compiler}, native, ROOTS, name))
        programs.update(apps._controls(ROOT, work, native, name))
        if set(programs) != set(LANGS):
            raise RuntimeError(f'incomplete comparison for {name}')
        apps._errors(name, work, programs)
        for scale in (1, 4, 16, 24 if name == 'jsonfmt' else 64):
            folder = work/f'{name}-{scale}'
            folder.mkdir()
            n, argv, stdin, expected = apps._fixture(name, folder, scale)
            result = {k: dict(ns=[], peak_kib=[], rss_kib=[], **sizes(programs[k])) for k in LANGS}
            row = dict(group='apps' if scale <= 16 else 'large', profile=work.name, name=name, n=n,
                       results=result, order=[], rss_order=[], stdout=sha256(expected).hexdigest(),
                       inputs={p.name: digest(p) for p in folder.iterdir()})
            yield row, programs, folder, argv, stdin, expected


def applications(dest, args, data, rng):
    launcher = dest/'start'
    sp.run(['clang', '-O2', HERE.parent/'harness/launch.c', '-o', launcher], check=True)
    for profile in PROFILES:
        work = dest/profile
        work.mkdir()
        jobs = list(workloads(work, profile == 'native'))
        # Shuffle whole applications as well as the build order within a case.
        for memory, rounds in [(False, args.trials + 2), (True, 20)]:
            for i in range(rounds):
                for row, programs, cwd, argv, stdin, expected in rng.sample(jobs, len(jobs)):
                    for _, k in ordered(LANGS, 1, rng):
                        ns, peak, _ = launch(launcher, [programs[k], *argv], cwd, *stdin, expected=expected)
                        result = row['results'][k]
                        if memory:
                            result['rss_kib'].append(peak)
                            row['rss_order'].append(k)
                        elif i >= 2:
                            result['ns'].append(ns)
                            result['peak_kib'].append(peak)
                            row['order'].append(k)
                if i % 5 == 0:
                    print(profile, 'rss' if memory else 'time', i, flush=True)
        data['rows'].extend(job[0] for job in jobs)
    args.reference, args.sizes = str(ROOTS['dev4']), []
    deployment.run_deployment(launcher, dest/'startup', PAIR, rng, args, data)
    for row in data['rows']:
        if row['group'] == 'deployment':
            row.pop('comparisons', None)
            argv, expected = START[row['name']]
            row['rss_order'] = []
            for _, k in ordered(row['results'], 20, rng):
                cwd = dest/'startup'/k
                _, peak, _ = launch(launcher, argv, cwd, expected=expected)
                row['rss_order'].append(k)
                row['results'][k].setdefault('rss_kib', []).append(peak)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('mode', choices=['cache', 'apps'])
    p.add_argument('--id', default='main')
    p.add_argument('--trials', type=int, default=20)
    p.add_argument('--batch-ms', type=float, default=2)
    p.add_argument('--cpu', type=int, default=4)
    args = p.parse_args()
    dest = LAB/args.id/('extra-' + args.mode)
    dest.mkdir()
    os.sched_setaffinity(0, [args.cpu])
    os.environ.update(XDG_CACHE_HOME=str(dest/'cache'), TEP_HOME=str(dest/'home'))
    data = dict(builds={}, checks={}, metadata=dict(**vars(args), order_seed=ORDER,
                drivers={k: digest(p) for k, p in PAIR.items()}), rows=[])
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        (cache if args.mode == 'cache' else applications)(dest, args, data, random.Random(ORDER))
    (dest/'raw.json.gz').write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))
