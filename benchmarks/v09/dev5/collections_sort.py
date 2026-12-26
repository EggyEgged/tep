"""Portable integer sorting and input-distribution diagnostic. Separate from the main suite."""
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

CASES = ('random', 'sorted', 'descending', 'nearly', 'duplicates', 'skew', 'organ', 'rotated')
MASK = 2**64 - 1


def oracle(case, n, seed):
    x = seed
    a = []
    for i in range(n):
        x = (x*6364136223846793005 + 1442695040888963407) & MASK
        a.append((x, i, n-i, i if i % 251 else x % n, x >> 59,
                  0 if x & 15 else x, min(i, n-i), (i + n//4) % n)[case])
    return sum(i*x for i, x in enumerate(sorted(a), 1)) & MASK


def build(path, lang, tep):
    path.mkdir(parents=True, exist_ok=True)
    commands = []

    def run(*args, output=None):
        commands.append(list(map(str, args)))
        sp.run(args, cwd=path, check=True, stdout=output)

    cc = 'gcc' if lang == 'gcc' else 'clang'
    flags = ['-O3', '-ffunction-sections', '-fdata-sections']
    objects = ['kernel.o']
    if lang in ('tep', 'dev4'):
        root = ROOT if lang == 'tep' else ROOT/'target/dev5/base'
        driver = tep if lang == 'tep' else root/'target/release/tep'
        with (path/'kernel.ll').open('wb') as out:
            run(driver, 'build', HERE/'collections.tep', '--release', '--lib', '--emit', 'ir', output=out)
        run('opt', '-passes=verify', '-disable-output', 'kernel.ll')
        run(cc, *flags, '-c', 'kernel.ll', '-o', 'kernel.o')
        run(cc, *flags, '-pthread', '-c', root/'runtime/host.c', '-o', 'host.o')
        objects.append('host.o')
    elif lang == 'rust':
        run('rustc', '--edition=2024', '--crate-type=staticlib', '-C', 'opt-level=3',
            '-C', 'codegen-units=1', '-C', 'panic=abort', HERE/'collections.rs', '-o', 'kernel.a')
        objects = ['kernel.a']
    else:
        run(cc, *flags, '-c', HERE/'collections.c', '-o', 'kernel.o')
    for exe, options in [('bench', []), ('alloc', ['-DALLOCATIONS', WRAP])]:
        run(cc, '-O3', '-DKERNEL=collections', *options, HERE.parent/'harness/driver.c', *objects,
            '-Wl,--gc-sections', '-pthread', '-lm', '-ldl', '-o', exe)
    return dict(commands=commands, sha256=digest(path/'bench'))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--candidate', type=Path, default=ROOT/'target/release/tep')
    p.add_argument('--cpu', type=int, default=6)
    p.add_argument('--rounds', type=int, default=20)
    p.add_argument('--out', type=Path, default=ROOT/'target/dev5/collections/distributions.json.gz')
    args = p.parse_args()
    out = args.out.resolve()
    if out.exists():
        p.error('choose a fresh --out')
    bins = {k: out.parent/'dist'/k for k in ('tep', 'dev4', 'gcc', 'clang', 'rust')}
    build_info = {k: build(v, k, args.candidate.resolve()) for k, v in bins.items()}
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(59023)
    rows = []
    for case, name in enumerate(CASES):
        for n in [1024, 4096, 16384]:
            samples = {k: [] for k in bins}
            reps = max(2, 32768//n)
            trials = []
            for i in range(args.rounds):
                seed = rng.randrange(1, 1 << 30)
                check = oracle(case, n, seed)
                order = list(bins)
                rng.shuffle(order)
                params = list(map(str, (case, n, seed, check, reps)))
                trials.append(dict(seed=seed, order=order, check=check))
                for lang in order:
                    result = sp.check_output([bins[lang]/'bench', *params])
                    samples[lang].append(list(map(int, result.split())))
            alloc = {k: list(map(int, sp.check_output([v/'alloc', *params]).split())) for k,v in bins.items()}
            rows.append(dict(name=name, n=n, reps=reps, trials=trials, samples=samples, alloc=alloc))
            print(name, n, *(f'{k} {statistics.median(s[0] for s in v)/reps/1000:.2f}' for k,v in samples.items()),
                  flush=True)
    data = dict(cpu=args.cpu, rounds=args.rounds, builds=build_info, rows=rows)
    out.write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == '__main__':
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main()
