"""Build and check the local scheduling application and Linux event dispatch probe."""
import argparse
import fcntl
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess as sp
import time

HERE = Path(__file__).resolve().parent
SUITE = HERE.parents[1]
ROOT = SUITE.parents[1]
LAB = ROOT / 'target/dev6'
WORK = LAB / 'async'
LANGS = ('dev5', 'dev6', 'gcc', 'clang', 'tokio')
WRAP = '-Wl,--wrap=malloc,--wrap=realloc,--wrap=calloc,--wrap=posix_memalign'
HEAP = ('allocations bytes peak_live retained_live peak_usable slack reallocations '
        'moved_payload copy_bytes sampled_stack unknown_frees arena retained_arena '
        'mmap non_top_free').split()
NAMES = ('direct-ready', 'direct-yield', 'spawn-yield', 'retry-jobs', 'idle')
SCHEDULE = 437109
FLAGS = '-O3 -ffp-contract=off -ffunction-sections -fdata-sections -pthread'.split()


def run(*cmd, out=None):
    if out:
        with out.open('wb') as stream:
            sp.run(cmd, stdout=stream, check=True)
    else:
        sp.run(cmd, check=True)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build():
    WORK.mkdir(parents=True, exist_ok=True)
    run('clang', '-O2', HERE/'launch.c', '-o', WORK/'launch')
    for name, source in [('driver', SUITE/'harness/driver.c'), ('heap', SUITE/'dev4/heap.c')]:
        run('clang', '-O3', '-DKERNEL=scheduler', '-c', source, '-o', WORK/(name+'-async.o'))
    products = {}
    for lang in LANGS:
        path = WORK / ('app-' + lang)
        path.mkdir(exist_ok=True)
        cc = 'gcc' if lang == 'gcc' else 'clang'
        link = [cc, '-Wl,--gc-sections']
        start = time.monotonic_ns()
        files = [path/'kernel.o']
        compiler = {}
        if lang in ('dev5', 'dev6'):
            tree = LAB/'base' if lang == 'dev5' else ROOT
            tep = tree/'target/release/tep'
            version = sp.check_output([tep, '--version'], text=True).strip()
            assert version == 'tep 0.9.0-dev.' + lang[-1]
            compiler = dict(compiler=sha(tep), version=version)
            run(tep, 'build', HERE/'scheduler.tep', '--release', '--lib', '--emit', 'ir',
                out=path/'kernel.ll')
            run('opt', '-passes=verify', '-disable-output', path/'kernel.ll')
            run(cc, *FLAGS, '-c', path/'kernel.ll', '-o', files[0])
            files.append(path/'host.o')
            run(cc, *FLAGS, '-c', tree/'runtime/host.c', '-o', files[-1])
        elif lang == 'tokio':
            run('cargo', 'build', '--locked', '--offline', '--release', '-j2',
                '--manifest-path', HERE/'Cargo.toml', '--target-dir', WORK/'tokio')
            files = [WORK/'tokio/release/libscheduler_tokio.a']
        else:
            run(cc, *FLAGS, '-c', HERE/'scheduler.c', '-o', files[0])
        libs = [*files, '-pthread', '-ldl', '-lm']
        run(*link, WORK/'driver-async.o', *libs, '-o', path/'bench')
        elapsed = time.monotonic_ns() - start
        run(*link, WORK/'heap-async.o', *libs, WRAP+',--wrap=free,--wrap=memcpy,--wrap=memmove',
            '-o', path/'heap')
        run('objdump', '-d', path/'bench', out=path/'bench.s')
        run('strip', '-o', path/'stripped', path/'bench')
        if lang in ('dev5', 'dev6'):
            run(cc, *FLAGS, '-I', tree/'runtime', HERE/'reactor.c', '-ldl', '-lm',
                '-o', path/'reactor')
            compiler['reactor_sha256'] = sha(path/'reactor')
        products[lang] = dict(sha256=sha(path/'bench'), heap_sha256=sha(path/'heap'),
                              stripped_bytes=(path/'stripped').stat().st_size,
                              build_ns=elapsed, **compiler)
    (WORK/'apps.json').write_text(json.dumps(products))


def expected(spec, n, seed):
    # Exact independent scalar oracle. Check the entire page in order.
    mode = spec % 10
    if mode == 4:
        return seed
    total = 0
    for b in range(spec // 1000):
        x = seed + b
        for i in range(n):
            if mode < 2:
                x = (x * 251 + 31) % 65521
                total += x
            else:
                job = seed + b + i
                x = job
                if mode == 3:
                    blocks = sum(1 + (job+a) % 4 for a in range(1 + job % 3))
                    for _ in range(blocks * (64 if job % 13 else 512)):
                        x = (x * 251 + 31) % 65521
                total += (i + 1) * x
    return total


def command(path, *args):
    return list(map(int, sp.check_output([path, *map(str, args)], timeout=30).split()))


def check():
    rng = random.Random(SCHEDULE)
    cases = [(1000+m, n, 17) for n in (0, 1, 2, 63, 64, 65) for m in range(4)]
    for _ in range(64):
        spec = 1000*rng.randint(1, 4) + rng.randrange(4)
        if spec % 10 >= 2:
            spec += 10 * rng.choice([0, 1, 2, 4])
        cases.append((spec, rng.randrange(130), rng.randrange(65521)))
    for spec, n, seed in cases:
        want = expected(spec, n, seed)
        for lang in LANGS:
            command(WORK/('app-'+lang)/'bench', spec, n, seed, want, 1)
    print(len(cases), 'edge/random cases verified on', len(LANGS), 'implementations', flush=True)


def scheduler(spec, n, seed, trials, rng):
    want = expected(spec, n, seed)
    args = [spec, n, seed, want]
    samples = {}
    order = ''.join(''.join(map(str, rng.sample(range(len(LANGS)), len(LANGS))))
                    for _ in range(trials))
    launch = [WORK/'launch', order, *map(str, args)]
    for lang in LANGS:
        path = WORK/('app-'+lang)
        # One identical complete workload for heap and timing. Fixed one
        # call per trial keeps thread creation and RSS accounting symmetric.
        heap = command(path/'heap', *args, 1)
        samples[lang] = dict(heap=dict(zip(HEAP, heap, strict=True)), trials=[])
        launch += [path/'bench', '1']
    lines = sp.check_output(launch, timeout=120).splitlines()
    for who, line, usage in zip(order, lines[::2], lines[1::2], strict=True):
        ns, cold, *counters = map(int, line.split())
        wall, rss, user, system, voluntary, involuntary = map(int, usage.split())
        samples[LANGS[int(who)]]['trials'].append(
            dict(ns=ns, cold_ns=cold, counters=counters, process_ns=wall, rss_kib=rss,
                 user_us=user, system_us=system, voluntary=voluntary, involuntary=involuntary))
    return dict(name=NAMES[spec % 10], spec=spec, n=n, workers=spec//10%100, seed=seed,
                batches=spec//1000, checksum=want, order=order, results=samples)


def reactor(n, rng):
    rounds = max(4, 6144//n)
    samples = dict(dev5=[], dev6=[])
    order = []
    for _ in range(20):
        order.append(rng.sample(list(samples), 2))
        check = set()
        for lang in order[-1]:
            t = command(WORK/('app-'+lang)/'reactor', n, rounds)
            check.add(t[3])
            samples[lang].append(dict(lookup_ns=t[0], dispatch_ns=t[1], transport_ns=t[2],
                                      checksum=t[3]))
        assert len(check) == 1
    return dict(n=n, rounds=rounds, order=order, trials=samples)


def measure(out):
    products = json.loads((WORK/'apps.json').read_text())
    for lang, product in products.items():
        path = WORK/('app-'+lang)
        for file, key in [('bench','sha256'), ('heap','heap_sha256'), ('reactor','reactor_sha256')]:
            if key in product:
                assert sha(path/file) == product[key]
    rng = random.Random(SCHEDULE)
    cpus = sorted(os.sched_getaffinity(0))
    all_workers = min(64, len(cpus))
    rows, reactors = [], []
    data = dict(builds=products, rows=rows, reactor=reactors, cpus=cpus, host=platform.platform(),
                order_seed=SCHEDULE, languages=LANGS)
    with (LAB/'measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for spec, n in [(1000, 32768), (1001, 32768), (1002, 128), (1002, 2048),
                        (32002, 256), (1003, 512), (8003, 128),
                        *[(1003+w*10, 512) for w in sorted({1, 2, 4, all_workers})],
                        *[(8003+w*10, 128) for w in sorted({1, 2, 4, all_workers})],
                        (1044, 1)]:
            os.sched_setaffinity(0, cpus if spec//10%100 else [cpus[min(4,len(cpus)-1)]])
            rows.append(scheduler(spec, n, 37, 20, rng))
            print(spec, n, [round(statistics.median(t['ns'] for t in r['trials'])/1000, 2)
                            for r in rows[-1]['results'].values()], flush=True)
        os.sched_setaffinity(0, [cpus[min(4,len(cpus)-1)]])
        for spec, n in [(8003, 157), (32002, 233), (1000, 40009), (1001, 40009)]:
            rows.append(scheduler(spec, n, 1907, 20, rng))
        for n in (64, 384, 768, 1536):
            reactors.append(reactor(n, rng))
        os.sched_setaffinity(0, cpus)
    with gzip.GzipFile(filename=str(out), mode='wb', mtime=0) as stream:
        stream.write(json.dumps(data, separators=(',', ':')).encode())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('phase', choices=['build', 'check', 'measure'])
    parser.add_argument('--output', type=Path, default=WORK/'async.json.gz')
    args = parser.parse_args()
    if args.phase == 'build':
        build()
    elif args.phase == 'check':
        check()
    else:
        measure(args.output)
