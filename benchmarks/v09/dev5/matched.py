"""Isolate the seven adverse rows by placing their hot functions at matching offsets."""
import argparse
import fcntl
import gzip
import hashlib
import json
import os
import random
import re
import statistics as st
import subprocess as sp

from matrix import LAB, GROUPS, ORDER, ROOT, SEED, digest
from measure import ordered

CASES = {'portable-library': 'box_drop', 'native-library': 'treeset', 'native-systems': 'parallel_sort_2'}
OFFSETS = (0, 16, 32, 48)


def select(name, system):
    if system:
        return name == 'systems' or name.startswith(('tep_par_', 'tep_rt_par_'))
    return 'TreeMap.' in name or name in ('library', 'tep.owners', 'tep_rt_buffer', 'tep_rt_append',
                                          'tep_rt_free', 'tep_rt_grow', 'tep_rt_box')


def hot(folder, group):
    entries = []
    for obj in ('kernel.o', 'host.o'):
        raw = (folder/obj).read_bytes()
        headers = sp.check_output(['objdump', '-h', folder/obj], text=True)
        for line in headers.splitlines():
            parts = line.split()
            if len(parts) < 6 or not parts[1].startswith('.text.'):
                continue
            name = parts[1][6:]
            if select(name, group == 'systems'):
                size, start = int(parts[2], 16), int(parts[5], 16)
                payload = raw[start:start+size]
                stable = re.sub('__instance[0-9]+', '__instance', name)
                entries.append((stable, size, hashlib.sha256(payload).hexdigest(), name))
    return sorted(entries)


def addresses(path, group):
    lines = sp.check_output(['nm', '-nS', path], text=True)
    return {fields[3]: int(fields[0], 16) for line in lines.splitlines()
            if len(fields := line.split()) == 4 and select(fields[3], group == 'systems')}


def main(dest):
    root = dest/'matched'
    root.mkdir()
    results = dict(builds={}, rows=[], input_seed=SEED, order_seed=ORDER)
    rng = random.Random(ORDER)
    for folder, name in CASES.items():
        profile, group = folder.split('-')
        m = next(m for m in GROUPS if m.__name__ == group)
        _, which, base, _ = next(c for c in m.CASES if c[0] == name)
        os.sched_setaffinity(0, [4, 0, 2, 6] if group == 'systems' else [4])
        bins = {}
        work = root/folder
        work.mkdir()
        for lang in ('dev4', 'tep'):
            src = dest/folder/lang
            hot_sections = hot(src, group)
            patterns = ' '.join(f'*(.text.{s[-1]})' for s in hot_sections)
            builds = dict(sections=hot_sections, original=addresses(src/'bench', group), positions={})
            results['builds'][folder+'/'+lang] = builds
            for offset in OFFSETS:
                key = f'{lang}-{offset}'
                script, exe = work/(key+'.ld'), work/key
                script.write_text('SECTIONS { .paired ALIGN(4096) : { . += '+str(offset)+'; '+
                                  patterns+' } } INSERT BEFORE .text;\n')
                sp.run(['clang', '-Wl,--gc-sections', '-Wl,-T,'+str(script), 'driver.o',
                        'kernel.o', 'host.o', *(['-lsqlite3'] if group == 'systems' else []),
                        '-pthread', '-ldl', '-lm', '-o', exe], cwd=src, check=True)
                bins[key] = exe
                builds['positions'][offset] = dict(sha256=digest(exe), addresses=addresses(exe, group))
        for offset in OFFSETS:
            positions = [results['builds'][folder+'/'+lang]['positions'][offset]['addresses']
                         for lang in ('dev4', 'tep')]
            assert positions[0] and sorted(positions[0].values()) == sorted(positions[1].values())
        for n in (base, 2*base, 4*base):
            params = list(map(str, (which, n, SEED, m.expected(which, n, SEED), 16)))
            order = list(ordered(bins, 30, rng))
            samples = {key: [] for key in bins}
            for _, key in order:
                samples[key].append(list(map(int, sp.check_output([bins[key], *params], cwd=work).split())))
            medians = {key: st.median(x[0] for x in rows)/16 for key, rows in samples.items()}
            ratios = [medians[f'dev4-{o}']/medians[f'tep-{o}'] for o in OFFSETS]
            results['rows'].append(dict(profile=profile, name=name, n=n, params=params, order=order,
                                        samples=samples, medians=medians, ratios=ratios))
            print(name, n, [round(r, 4) for r in ratios], flush=True)
    (dest/'matched.json.gz').write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--id', default='main')
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main(LAB/parser.parse_args().id)
