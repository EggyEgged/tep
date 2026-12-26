"""Profile verified CLI binaries, then link the native tep IR with an untimed heap census."""
import argparse
from bisect import bisect_right
from collections import Counter
import fcntl
import gzip
import hashlib
import json
import os
import struct
import subprocess as sp

from matrix import LAB, ROOT, HERE, WRAP, digest
from study import FIELDS

COMMAND = dict(csvstats=['stats.csv'], jsonfmt=['--compact', 'data.json'], calc=[], wordfreq=['words'])


def heap_driver(work):
    # A full dev.4 table has over 500,000 simultaneous clients. Increase
    # the probe's own static table and corresponding hash width only.
    base = (HERE.parent/'dev4/heap.c').read_text()
    base = base.split('int main(int argc,', 1)[0]
    assert base.count('17') == 2
    census = (HERE/'heap.c').read_text().replace('#include "../dev4/heap.c"', base.replace('17', '21'))
    source = census + r'''
__attribute__((constructor)) static void begin_census(void) {
    __asm__ volatile("mov %%rsp, %0" : "=r"(caller) : : "memory");
}
__attribute__((destructor)) static void report_census(void) {
    struct mallinfo2 m = mallinfo2();
    fprintf(stderr, "%zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu\n",
            calls, requested, peak, live, peak_usable, slack, resizes, moved,
            (size_t)copied, depth, unknown, m.arena, m.uordblks, m.hblkhd,
            m.fordblks - m.keepcost);
}
'''
    sp.run(['clang', '-O2', '-Wall', '-Werror', '-ffunction-sections', '-c', '-x', 'c',
            '-', '-o', work/'counter.o'], input=source.encode(), check=True)


def profile(exe, trace, count, invoke):
    trace.write_bytes(b'')
    for _ in range(count):
        assert not invoke(exe, dict(os.environ, LD_PRELOAD=str(trace.parent/'sample.so'),
                                    TEP_SAMPLE_FILE=str(trace)))
    hits = Counter()
    symbols = []
    for line in sp.check_output(['nm', '-nSC', exe], text=True).splitlines():
        fields = line.split(maxsplit=3)
        if len(fields) == 4 and fields[2] in 'tTwW':
            symbols.append((int(fields[0], 16), int(fields[1], 16), fields[3]))
    offsets = [row[0] for row in symbols]
    for pc, in struct.iter_unpack('Q', trace.read_bytes()):
        idx = bisect_right(offsets, pc)-1
        if idx < 0 or pc >= symbols[idx][0]+symbols[idx][1]:
            hits['[shared libraries or unsymbolized]'] += 1
        else:
            hits[symbols[idx][2]] += 1
    return dict(runs=count, samples=hits.total(), counts=dict(hits.most_common()))


def main(dest):
    work = dest/'app-profile'
    work.mkdir()
    apps = dest/'extra-apps'
    with gzip.open(apps/'raw.json.gz') as f:
        raw = json.load(f)
    os.sched_setaffinity(0, [4])
    heap_driver(work)
    sp.run(['clang', '-shared', '-fPIC', '-O2', HERE.parent/'profiling/sample.c',
            '-o', work/'sample.so'], check=True)
    flags = WRAP + ',--wrap=free,--wrap=memcpy,--wrap=memmove,--wrap=asprintf,--wrap=__getdelim'
    records = []
    for row in raw['rows']:
        if row['group'] != 'large':
            continue
        name, n, build = row['name'], row['n'], row['profile']
        root = apps/build
        cwd = root/f'{name}-{24 if name == "jsonfmt" else 64}'
        stdin = (cwd/'expressions').read_bytes() if name == 'calc' else b''

        def invoke(exe, env=None):
            output = sp.run([exe, *COMMAND[name]], cwd=cwd, input=stdin, env=env,
                            capture_output=True, check=True)
            assert hashlib.sha256(output.stdout).hexdigest() == row['stdout']
            return output.stderr

        for lang in ('dev4', 'tep'):
            path = root/lang/name
            exe = path/name
            assert digest(exe) == row['results'][lang]['sha256']
            info = dict(profile=build, name=name, n=n, lang=lang, sha256=digest(exe))
            if build == 'portable':
                info['histogram'] = profile(exe, work/'trace', 60, invoke)
            else:
                obj = work/(lang+'-'+name)
                sp.run(['clang', '-O3', '-march=native', '-ffp-contract=off', '-pthread',
                        '-ffunction-sections', '-fdata-sections', path/'app.ll', path.parent/'host.o',
                        work/'counter.o', flags, '-Wl,--gc-sections', '-lm', '-ldl', '-o', obj], check=True)
                samples = [dict(zip(FIELDS, map(int, invoke(obj).split()), strict=True)) for _ in range(3)]
                info['observations'] = samples
                print(name, lang, *(samples[0][k] for k in ('calls', 'bytes', 'peak_live',
                                                           'unknown_frees', 'retained_live')), flush=True)
            records.append(info)
    (dest/'app-profile.json.gz').write_bytes(gzip.compress(json.dumps(records).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        main(LAB/p.parse_args().id)
