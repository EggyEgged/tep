"""Build frozen controls and a candidate, then serialize verified timing and heap passes."""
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
sys.path.insert(0, str(HERE.parent / 'dev3'))
from prepare import GROUPS, PROFILES, compile_checked, inputs, systems
from build import ROOT, digest, WRAP
from measure import verify, ORDER, SEED
from sweep import kernel, runtime_inputs, schedule
from run import metadata, version

BASE = ROOT / 'target/dev4/base'
LANGS = ('tep', 'dev3', 'gcc', 'clang', 'rust')
DRIVERS = {'dev3': BASE / 'target/release/tep', 'tep': ROOT / 'target/release/tep'}


def build_groups(dest, langs, args):
    data = dict(builds={}, checks={}, inputs=inputs())
    for profile in PROFILES:
        for module in GROUPS:
            group = module.__name__
            folder = f'{profile}-{group}'
            bins = {}
            for lang in langs:
                key = f'{profile}/{group}/{lang}'
                print('build', key, flush=True)
                root = BASE if lang == 'dev3' else ROOT
                data['builds'][key] = compile_checked(dest, group, lang, DRIVERS.get(lang), root, profile)
                bins[lang] = dest / folder / lang
            data['checks'][folder] = verify(module, module.CASES, bins, 4)
    if data['inputs'] != inputs():
        raise RuntimeError('benchmark inputs changed')
    return data


def measure(dest, args):
    controls = json.loads((dest / 'controls.json').read_text())
    info = metadata(DRIVERS, args)
    info.update(runtime=runtime_inputs(), base_manifest=digest(BASE.with_suffix('.sha256')))
    if (controls['inputs'] != inputs() or info['tools'] != controls['tools']
            or controls['driver'] != digest(DRIVERS['dev3'])):
        raise ValueError('controls changed')
    data = build_groups(dest, ['tep'], args)
    data.update(metadata=info, controls=controls['checks'], rows=[])
    data['builds'].update(controls['builds'])
    if info['runtime'] != runtime_inputs() or digest(DRIVERS['tep']) != info['compilers']['tep']['sha256']:
        raise ValueError('compiler changed')
    launcher = dest / 'launch'
    sp.run(['clang', '-O2', HERE.parent / 'dev3/launch.c', '-o', launcher], check=True)
    rng = random.Random(ORDER)
    for profile in PROFILES:
        for module in GROUPS:
            group = module.__name__
            bins = {lang: dest / f'{profile}-{group}' / lang for lang in LANGS}
            os.sched_setaffinity(0, args.cpus if module is systems else args.cpus[:1])
            for lang, path in bins.items():
                build = data['builds'][f'{profile}/{group}/{lang}']
                for exe, field in [('bench', 'sha256'), ('alloc', 'alloc_sha256')]:
                    if digest(path / exe) != build[field]:
                        raise ValueError(f'changed link {path}')
            for case in module.CASES:
                for scale in (1, 2, 4):
                    row = kernel(launcher, module, case, case[2]*scale, profile, bins, rng, args)
                    data['rows'].append(row)
                    with (dest / 'timing.jsonl').open('a') as out:
                        print(json.dumps(row), file=out)
                print(len(data['rows']), profile, case[0], flush=True)
    (dest / 'timing.json').write_text(json.dumps(data))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('phase', choices=['controls', 'time', 'memory'])
    p.add_argument('--id', default='main')
    p.add_argument('--cpus', type=int, nargs='+', default=[4, 0, 2, 6])
    p.add_argument('--trials', type=int, default=30)
    p.add_argument('--batch-ms', type=float, default=.5)
    args = p.parse_args()
    if Path(args.id).name != args.id or args.trials < 20 or args.batch_ms <= 0:
        p.error('use a fresh run ID, positive duration and at least 20 rounds')
    dest = ROOT / 'target/dev4' / args.id
    lock = ROOT / 'target/v09/.timing'
    lock.parent.mkdir(exist_ok=True, parents=True)
    with lock.open('a') as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        os.environ.update(XDG_CACHE_HOME=str(dest / 'cache'), TEP_HOME=str(dest / 'home'))
        if args.phase == 'controls':
            dest.mkdir()
            sp.run(['sha256sum', '--check', '--quiet', BASE.with_suffix('.sha256')], cwd=BASE, check=True)
            if version(DRIVERS['dev3'], '--version') != 'tep 0.9.0-dev.3':
                raise ValueError('invalid reference')
            data = build_groups(dest, LANGS[1:], args)
            data.update(driver=digest(DRIVERS['dev3']), tools=metadata({}, args)['tools'])
            (dest / 'controls.json').write_text(json.dumps(data))
        elif args.phase == 'time':
            if (dest / 'timing.jsonl').exists() or version(DRIVERS['tep'], '--version') != 'tep 0.9.0-dev.4':
                raise ValueError('expected a fresh run and dev.4 compiler')
            measure(dest, args)
        else:
            memory(dest)


FIELDS = ('calls bytes peak_live retained_live peak_usable max_slack reallocations '
          'moved_payload copy_calls_bytes sampled_stack unknown_frees arena retained_arena '
          'mmap non_top_free').split()


def heap_link(path, group, lang):
    objects = ['kernel.a'] if lang == 'rust' else ['kernel.o']
    if lang in DRIVERS:
        objects += ['host.o']
    sp.run(['clang', '-O2', '-Wall', '-Wextra', '-Werror', '-DKERNEL=' + group,
            '-c', HERE / 'heap.c', '-o', 'heap.o'], cwd=path, check=True)
    sp.run(['gcc' if lang == 'gcc' else 'clang', '-Wl,--gc-sections', 'heap.o', *objects,
            WRAP + ',--wrap=free,--wrap=memcpy,--wrap=memmove', '-lsqlite3', '-pthread',
            '-ldl', '-lm', '-o', 'heap'], cwd=path, check=True)


def census(path, case, n, seed, checksum, rounds=1):
    args = map(str, (case, n, seed, checksum, rounds))
    result = sp.check_output([path / 'heap', *args], cwd=path, timeout=60)
    return dict(zip(FIELDS, map(int, result.split()), strict=True))


def rss(launcher, bins, results, params, rng):
    # All languages get exactly three complete calls (including two warmups).
    order = schedule(bins, 20, rng)
    cmd = [launcher, order, *map(str, params)]
    for path in bins.values():
        cmd.extend([path, '1'])
    lines = sp.check_output(cmd, timeout=120).splitlines()
    names = list(bins)
    for idx, result, usage in zip(order, lines[::2], lines[1::2], strict=True):
        sample = results[names[int(idx)]]
        sample.setdefault('rss_kib', []).append(int(usage.split()[1]))
    return order


def memory(dest):
    data = json.loads((dest / 'timing.json').read_text())
    ids = {case[0]: case[1] for m in GROUPS for case in m.CASES}
    rng = random.Random(ORDER + 1)
    cpus = data['metadata']['args']['cpus']
    built = set()
    for index, row in enumerate(data['rows']):
        group, profile = row['group'], row['profile']
        os.sched_setaffinity(0, cpus if group == 'systems' else cpus[:1])
        bins = {lang: dest / f'{profile}-{group}' / lang for lang in LANGS}
        params = ids[row['name']], row['n'], SEED, row['checksum']
        row['rss_order'] = rss(dest / 'launch', bins, row['results'], params, rng)
        for lang, sample in row['results'].items():
            path = dest / f'{profile}-{group}' / lang
            if path not in built:
                heap_link(path, group, lang)
                built.add(path)
            sample['heap'] = [census(path, ids[row['name']], row['n'], SEED, row['checksum'])
                              for _ in range(3)]
        if index % 12 == 0:
            print(profile, row['name'], flush=True)
    out = dest / 'raw.json.gz'
    with out.open('xb') as f:
        f.write(gzip.compress(json.dumps(data, separators=(',', ':')).encode(), mtime=0))


if __name__ == '__main__':
    main()
