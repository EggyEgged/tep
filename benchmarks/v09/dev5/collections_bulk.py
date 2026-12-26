"""Intra-build API pilot. Check every observation, count allocation traffic separately."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import statistics
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent/'harness'))
from build import ROOT, digest, WRAP

CASES = ('push', 'extend', 'from_vec', 'owned', 'borrowed')


def expected(which, n, seed):
    if which < 3:
        data = sorted(((i + seed)*48271 % 65521 for i in range(n)), reverse=True)
        return sum(i*x for i,x in enumerate(data[:32],1))
    keys = ['hello', 'hello', 'tep', 'tep', 'é', 'É', '', 'é']
    text = [keys[(i+seed) % len(keys)] for i in range(n)]
    return len(set(text)) + sum(1+len(x.encode()) for x in text)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--candidate', type=Path, default=ROOT/'target/release/tep')
    p.add_argument('--cpu', type=int, default=6)
    p.add_argument('--out', type=Path, default=ROOT/'target/dev5/collections/bulk.json.gz')
    args = p.parse_args()
    path = args.out.resolve().parent/'bulk'
    path.mkdir(exist_ok=True,parents=True)
    if args.out.exists():
        p.error('choose a fresh --out')
    commands = []

    def run(*cmd, output=None):
        commands.append(list(map(str,cmd)))
        sp.run(cmd,cwd=path,stdout=output,check=True)

    with (path/'kernel.ll').open('wb') as f:
        run(args.candidate.resolve(), 'build', HERE/'collections_bulk.tep', '--release', '--lib', '--emit', 'ir', output=f)
    run('opt','-passes=verify','-disable-output','kernel.ll')
    for src,target in [('kernel.ll','kernel.o'), (ROOT/'runtime/host.c','host.o')]:
        run('clang','-O3','-fdata-sections','-ffunction-sections','-pthread','-c',src,'-o',target)
    for exe,flags in [('bench',[]),('alloc',['-DALLOCATIONS',WRAP])]:
        run('clang','-O3','-DKERNEL=collections_bulk',*flags,HERE.parent/'harness/driver.c',
            'kernel.o','host.o','-Wl,--gc-sections','-pthread','-lm','-ldl','-o',exe)

    os.sched_setaffinity(0,[args.cpu])
    rng = random.Random(159)
    data = dict(cpu=args.cpu, commands=commands, sha256=digest(path/'bench'), rows=[])
    for n in [256, 1024, 4096, 16384]:
        reps = 65536//n
        times = {k: [] for k in CASES}
        traffic = {}
        trials = []
        for trial in range(15):
            order = list(CASES)
            rng.shuffle(order)
            seed = rng.randrange(1,65521)
            trials.append(dict(order=order, seed=seed))
            for key in order:
                which = CASES.index(key)
                params = list(map(str,(which, n, seed, expected(which,n,seed), reps)))
                times[key].append(list(map(int, sp.check_output([path/'bench', *params]).split())))
                if not trial:
                    traffic[key] = list(map(int, sp.check_output([path/'alloc', *params]).split()))
        data['rows'].append(dict(n=n,reps=reps,trials=trials,samples=times,alloc=traffic))
        for key,values in times.items():
            print(key, n, round(statistics.median(x[0] for x in values)/reps/1000,2), *traffic[key])
    args.out.write_bytes(gzip.compress(json.dumps(data).encode(),mtime=0))


if __name__ == '__main__':
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main()
