"""Relink unchanged objects and vary seeds for primary timing losses and branch-sensitive cases."""
import argparse
import csv
import fcntl
import gzip
import json
import os
import random
import statistics as st
import subprocess as sp

from scores import summarize_rows
from matrix import ROOT, GROUPS, ORDER, digest, HERE
from measure import ordered


def binaries(folder, dest, group):
    for lang in ('dev5', 'tep'):
        path = folder / lang
        for pad in (0, 64, 144, 256, 512):
            label = f'{lang}-{pad}'
            if not pad:
                exe = path / 'bench'
            else:
                exe = dest / label
                source = f'.section .text.layout,"ax"\n.globl pad\npad:\n.fill {pad},1,0x90\n'
                sp.run(['clang', '-c', '-x', 'assembler', '-', '-o', exe.with_suffix('.o')],
                       input=source.encode(), check=True)
                sp.run(['clang', '-Wl,--gc-sections,-u,pad', 'driver.o', exe.with_suffix('.o'),
                        'kernel.o', 'host.o', *(['-lsqlite3'] if group == 'systems' else []),
                        '-pthread', '-ldl', '-lm', '-o', exe], cwd=path, check=True)
            yield label, exe


def study(args):
    dest = ROOT / 'target/dev6' / args.id
    raw = json.loads((dest / 'timing.json').read_text())
    modules = {m.__name__: m for m in GROUPS}
    output = dict(order_seed=ORDER + 625, cpu=args.cpu, builds={}, rows=[])
    rng = random.Random(ORDER + 625)
    jobs = {}
    focus = {case[0] for m in GROUPS if m.__name__ == 'systems' for case in m.CASES}
    with (HERE.parent/'results/linux-x64-dev5/measurements.csv').open() as f:
        prior = {(r['profile'], r['name'], int(r['n'])) for r in csv.DictReader(f)
                 if r['lang'] == 'tep' and r['time_vs_dev4'] == 'loss'}
    for row, summary in zip(raw['rows'], summarize_rows(raw), strict=True):
        name, n, group, profile = row['name'], row['n'], row['group'], row['profile']
        module = modules[group]
        _, which, base, _ = next(c for c in module.CASES if c[0] == name)
        loss = summary['scores']['dev5']['time'] == 'loss'
        # Also retest the initially adverse two-worker cases and every size
        # of the headline optimizations. These observations stay exploratory.
        spotlight = name in ('parallel_sum_2', 'parallel_sort_2', 'async_spawn_yield',
                             'buffered_lines', 'atomic_two_threads', 'cancel_child')
        if not (loss or (profile, name, n) in prior or spotlight or (name in focus and n == base * 2)):
            continue
        folder = f'{profile}-{group}'
        work = dest / 'layouts' / folder
        if folder not in jobs:
            work.mkdir(parents=True)
            jobs[folder] = dict(binaries(dest / folder, work, group))
            for label, exe in jobs[folder].items():
                symbols = sp.check_output(['nm', '-n', exe], text=True).splitlines()
                address = next(line.split()[0] for line in symbols if line.endswith(' T ' + group))
                output['builds'][folder + '/' + label] = dict(sha256=digest(exe), address=address)
        bins = jobs[folder]
        os.sched_setaffinity(0, [args.cpu, 0, 2, 6] if group == 'systems' else [args.cpu])
        seeds = [rng.randrange(1, 65536) for _ in range(args.trials)]
        checks = [module.expected(which, n, seed) for seed in seeds]
        results = {k: dict(ns=[], events=[]) for k in bins}
        reps = max(1, round(800000 / max(s['time'] for k, s in summary['results'].items()
                                          if k in ('dev5', 'tep'))))
        order = list(ordered(bins, args.trials, rng))
        for i, label in order:
            cmd = [bins[label], *map(str, (which, n, seeds[i], checks[i], reps))]
            elapsed, _, *events = map(int, sp.check_output(cmd, cwd=work, timeout=30).split())
            results[label]['ns'].append(elapsed / reps)
            if len(events) == 4:
                results[label]['events'].append([x / reps for x in events])
        pairs = []
        for pad in (0, 64, 144, 256, 512):
            before, after = [results[f'{lang}-{pad}']['ns'] for lang in ('dev5', 'tep')]
            pairs.append(st.median(before) / st.median(after))
        print(profile, name, n, [round(r, 3) for r in pairs], flush=True)
        output['rows'].append(dict(profile=profile, name=name, n=n, reps=reps, seeds=seeds,
                                   primary_loss=loss, ratios=pairs, results=results, order=order))
    with (dest / 'layouts.json.gz').open('xb') as out:
        out.write(gzip.compress(json.dumps(output).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    p.add_argument('--cpu', type=int, default=4)
    p.add_argument('--trials', type=int, default=20)
    with (ROOT / 'target/dev6/measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        study(p.parse_args())
