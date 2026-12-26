"""Recheck adverse peaks, profile the final links, and preserve code generation evidence."""
import argparse
import fcntl
import gzip
import json
import os
import random
import re
import subprocess as sp
import tempfile
from pathlib import Path

from scores import summarize_rows
from matrix import HERE, GROUPS, ROOT, ROOTS, LAB, SEED, ORDER, census, digest
from measure import ordered


def inspect(path, lang, native):
    ir = (path/'kernel.ll').read_text()
    functions = re.findall(r'^define [^\n]+@tep\.(?:format_rows|text_work|parse_numbers|'
                           r'csv_roundtrip|json_roundtrip|\w+_Vec\.(?:sort_unstable|dedup))\(.*?^}',
                           ir, re.S | re.M)
    assert functions
    disasm = (path/'bench.s').read_text()
    symbols = re.split(r'(?=^[0-9a-f]+ <[^>]+>:$)', disasm, flags=re.M)
    match = re.compile(r'(?:library>|tep\.(?:format_rows|parse_numbers|text_work|json_roundtrip|'
                       r'csv_roundtrip|\w+_Vec\.(?:sort_unstable|dedup))|'
                       r'tep_rt_(?:decimal|valid_utf8|find|fmt_int|sort|dedup)|sort_(?:radix|dense|quick))')
    selected = [s for s in symbols if match.search(s.split('\n', 1)[0])]
    assert selected
    frames = {}
    with tempfile.TemporaryDirectory() as tmp:
        for source in (path/'kernel.ll', ROOTS[lang]/'runtime/host.c'):
            sp.run(['clang', '-O3', '-ffp-contract=off', '-ffunction-sections', '-fdata-sections',
                    '-pthread', *(['-march=native'] if native else []), '-fstack-usage',
                    '-c', source, '-o', 'probe.o'], cwd=tmp, check=True)
            frames[source.name] = (Path(tmp)/'probe.su').read_text().splitlines()
    return dict(sha256=digest(path/'bench'), ir=functions, assembly=selected, frames=frames)


def diagnose(dest):
    with gzip.open(dest/'raw.json.gz') as f:
        raw = json.load(f)
    rows = list(summarize_rows(raw))
    modules = {m.__name__: m for m in GROUPS}
    record = dict(links={}, profiles={}, peaks=[], seed=SEED)
    os.sched_setaffinity(0, [4])
    for profile in ('portable', 'native'):
        for lang in ('dev4', 'tep'):
            path = dest/f'{profile}-library'/lang
            info = inspect(path, lang, profile == 'native')
            assert info['sha256'] == raw['builds'][f'{profile}/library/{lang}']['sha256']
            record['links'][f'{profile}/{lang}'] = info
    rng = random.Random(ORDER)
    for r in rows:
        name, n, group, profile = [r[k] for k in ('name', 'n', 'group', 'profile')]
        folder = dest/f'{profile}-{group}'
        m = modules[group]
        _, which, base, _ = next(case for case in m.CASES if case[0] == name)
        params = which, n, SEED, m.expected(which, n, SEED)
        if r['scores']['dev4']['heap'] == 'loss' or (profile == 'native' and
                                                      name == 'parallel_sum_2' and n == 65536):
            os.sched_setaffinity(0, [4, 0, 2, 6] if group == 'systems' else [4])
            samples = dict(tep=[], dev4=[])
            for _, lang in ordered(samples, 100, rng):
                samples[lang].append(census(folder/lang, *params))
            record['peaks'].append(dict(name=name, n=n, profile=profile, samples=samples))
        if group != 'library' or profile != 'portable' or n != base:
            continue
        if name not in {'sort_dedup', 'string_build', 'string_find', 'string_replace', 'string_split',
                        'utf8_validate', 'integer_parse', 'float_parse', 'format_interpolate',
                        'json_roundtrip', 'csv_roundtrip', 'hashmap_lookup', 'hashmap_remove',
                        'hashset', 'deque', 'binary_heap', 'treemap', 'vec_growth'}:
            continue
        os.sched_setaffinity(0, [4])
        for lang in ('dev4', 'tep'):
            reps = max(1, round(180_000_000/r['results'][lang]['time']))
            trace = sp.check_output(['python3', HERE.parent/'profiling/sample.py', '--runs', '1',
                                     folder/lang/'bench', *map(str, (*params, reps))])
            record['profiles'][f'{name}/{lang}'] = json.loads(trace)
        print(name, flush=True)
    (dest/'diagnostics.json.gz').write_bytes(gzip.compress(json.dumps(record).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        diagnose(LAB/p.parse_args().id)
