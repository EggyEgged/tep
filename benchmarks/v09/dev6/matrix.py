"""Ten implementations, original workloads and flags, dev.5 live-heap accounting."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'dev4'))
from study import (GROUPS, PROFILES, ROOT, WRAP, ORDER, SEED, census, compile_checked, digest,
                   inputs, kernel, metadata, rss, runtime_inputs, systems, verify, version)
from prepare import BASE as REV08, DEV1, check_tree

LAB = ROOT / 'target/dev6'
ROOTS = dict(tep=ROOT, dev5=LAB/'base', dev4=ROOT/'target/dev5/base', dev3=ROOT/'target/dev4/base',
             dev2=ROOT/'target/dev3/dev2', dev1=ROOT/'target/dev2/reference',
             tep08=ROOT/'target/v09/reference')
DRIVERS = {k: v/'target/release/tep' for k, v in ROOTS.items()}
DRIVERS.update(tep08=ROOT/'target/v09/baseline/release/tep', dev1=ROOT/'target/dev2/tep1',
               dev2=ROOTS['dev2']/'tep')
LANGS = (*DRIVERS, 'gcc', 'clang', 'rust')
# Predeclared in KiB. Compare candidate upper RSS bound to rival lower bound.
RSS_MARGIN = 64


def references():
    check_tree(ROOTS['tep08'], REV08)
    check_tree(ROOTS['dev1'], DEV1)
    manifests = {}
    for lang in ('dev2', 'dev3', 'dev4', 'dev5'):
        root = ROOTS[lang]
        manifest = root.with_suffix('.sha256')
        sp.run(['sha256sum', '--check', '--quiet', manifest], cwd=root, check=True)
        manifests[lang] = digest(manifest)
    for i, lang in enumerate(reversed(list(DRIVERS)[1:])):
        expected = f'0.9.0-dev.{i}' if i else '0.8.0-dev.1'
        if version(DRIVERS[lang], '--version') != f'tep {expected}':
            raise ValueError(f'wrong reference {lang}')
    return manifests


def build(dest, langset, data):
    for profile in PROFILES:
        for module in GROUPS:
            group = module.__name__
            folder = f'{profile}-{group}'
            bins = {}
            for lang in langset:
                key = f'{profile}/{group}/{lang}'
                print('build', key, flush=True)
                data['builds'][key] = compile_checked(dest, group, lang, DRIVERS.get(lang),
                                                       ROOTS.get(lang), profile)
                bins[lang] = dest / folder / lang
            data['checks'][folder + '-' + langset[0]] = verify(module, module.CASES, bins, 4)
    if inputs() != data['inputs']:
        raise ValueError('workload changed during builds')


def prepare(dest, args):
    dest.mkdir()
    data = dict(builds={}, checks={}, inputs=inputs(), manifests=references(),
                drivers={k: digest(v) for k, v in DRIVERS.items() if k != 'tep'},
                tools=metadata({}, args)['tools'])
    build(dest, LANGS[1:], data)
    (dest/'controls.json').write_text(json.dumps(data))


def checked_bins(dest, data, profile, group):
    bins = {k: dest/f'{profile}-{group}'/k for k in LANGS}
    for k, path in bins.items():
        build = data['builds'][f'{profile}/{group}/{k}']
        for name, field in [('bench', 'sha256'), ('alloc', 'alloc_sha256')]:
            if digest(path/name) != build[field]:
                raise ValueError(f'modified {path/name}')
    return bins


def time_study(dest, args):
    data = json.loads((dest/'controls.json').read_text())
    meta = metadata(DRIVERS, args)
    meta.update(runtime=runtime_inputs(), rss_margin_kib=RSS_MARGIN)
    if (meta['tools'] != data['tools'] or data['inputs'] != inputs()
            or data['manifests'] != references() or any(
                digest(DRIVERS[k]) != v for k, v in data['drivers'].items())):
        raise ValueError('controls changed')
    if version(DRIVERS['tep'], '--version') != 'tep 0.9.0-dev.6':
        raise ValueError('expected dev.6')
    build(dest, ['tep'], data)
    if (meta['runtime'] != runtime_inputs() or digest(DRIVERS['tep']) != meta['compilers']['tep']['sha256']
            or meta['product_sources_sha256'] != metadata({}, args)['product_sources_sha256']):
        raise ValueError('candidate changed')
    launcher = dest/'launch'
    sp.run(['clang', '-O2', HERE/'launch.c', '-o', launcher], check=True)
    data.update(metadata=meta, rows=[])
    rng = random.Random(ORDER)
    usage = dest/'process-usage.txt'
    os.environ['TEP_LAB_USAGE'] = str(usage)
    meta['usage_fields'] = ['user_us', 'system_us', 'voluntary', 'involuntary', 'minor', 'major']
    with (dest/'timing.jsonl').open('x') as out:
        for profile in PROFILES:
            for module in GROUPS:
                group = module.__name__
                bins = checked_bins(dest, data, profile, group)
                os.sched_setaffinity(0, args.cpus if module is systems else args.cpus[:1])
                for case in module.CASES:
                    for scale in (1, 2, 4):
                        r = kernel(launcher, module, case, case[2]*scale, profile, bins, rng, args)
                        for step, entry in zip(r['order'], usage.read_text().splitlines(), strict=True):
                            tag, *values = entry.split()
                            if tag != step or len(values) != len(meta['usage_fields']):
                                raise ValueError('launcher accounting out of order')
                            sample = r['results'][LANGS[int(step)]]
                            sample.setdefault('usage', []).append(list(map(int, values)))
                        data['rows'].append(r)
                        print(json.dumps(r), file=out, flush=True)
                    print(len(data['rows']), profile, case[0], flush=True)
    (dest/'timing.json').write_text(json.dumps(data))


def heap_link(path, group, lang):
    objects = ['kernel.a'] if lang == 'rust' else ['kernel.o']
    if lang in DRIVERS:
        objects += ['host.o']
    sp.run(['clang', '-O2', '-Wall', '-Wextra', '-Werror', '-DKERNEL=' + group,
            '-c', HERE.parent/'dev5/heap.c', '-o', 'heap.o'], cwd=path, check=True)
    flags = WRAP + ',--wrap=free,--wrap=memcpy,--wrap=memmove,--wrap=asprintf,--wrap=__getdelim'
    sp.run(['gcc' if lang == 'gcc' else 'clang', '-Wl,--gc-sections', 'heap.o', *objects,
            flags, '-lsqlite3', '-pthread', '-ldl', '-lm', '-o', 'heap'], cwd=path, check=True)


def memory(dest):
    data = json.loads((dest/'timing.json').read_text())
    ids = {case[0]: case[1] for m in GROUPS for case in m.CASES}
    rng = random.Random(ORDER + 1)
    cpus = data['metadata']['args']['cpus']
    groups = {}
    for index, row in enumerate(data['rows']):
        group, profile = row['group'], row['profile']
        os.sched_setaffinity(0, cpus if group == 'systems' else cpus[:1])
        if (profile, group) not in groups:
            bins = checked_bins(dest, data, profile, group)
            for lang, path in bins.items():
                heap_link(path, group, lang)
            groups[profile, group] = bins
        bins = groups[profile, group]
        params = ids[row['name']], row['n'], SEED, row['checksum']
        row['rss_order'] = rss(dest/'launch', bins, row['results'], params, rng)
        for lang, sample in row['results'].items():
            sample['heap'] = [census(bins[lang], *params) for _ in range(3)]
        if index % 12 == 0:
            print(index, profile, row['name'], flush=True)
    with (dest/'raw.json.gz').open('xb') as f:
        f.write(gzip.compress(json.dumps(data, separators=(',', ':')).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('phase', choices=['controls', 'time', 'memory'])
    p.add_argument('--id', default='main')
    p.add_argument('--cpus', type=int, nargs='+', default=[4, 0, 2, 6])
    p.add_argument('--trials', type=int, default=30)
    p.add_argument('--batch-ms', type=float, default=.5)
    args = p.parse_args()
    if Path(args.id).name != args.id or args.trials < 20 or not args.batch_ms > 0:
        p.error('use a fresh run ID, positive duration and at least 20 rounds')
    dest = LAB/args.id
    with (LAB/'measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.environ.update(XDG_CACHE_HOME=str(dest/'cache'), TEP_HOME=str(dest/'home'))
        if args.phase == 'controls':
            prepare(dest, args)
        elif args.phase == 'time':
            time_study(dest, args)
        else:
            memory(dest)
