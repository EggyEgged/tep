"""Track repeated complete operations and post-destruction state. Linux x86-64."""
import argparse
import fcntl
import gzip
import json
import os
import subprocess as sp

from matrix import HERE, LAB, SEED, WRAP, digest, systems

CASES = {4: (2048, 512), 5: (128, 512), 10: (2048, 2048),
         11: (2048, 2048), 12: (16384, 256), 20: (2048, 2048)}
PROBES = {
    'normal': ('rss_kib', 'threads', 'fds', 'arena', 'glibc_live', 'mapped'),
    'census': ('allocations', 'bytes', 'peak_live', 'retained_live', 'live_count', 'unknown_frees')
}


def series(dest):
    out = []
    for lang in ('dev5', 'tep'):
        path = dest/'portable-systems'/lang
        for probe, fields in PROBES.items():
            args = ['clang', '-O2', '-Wall', '-Wextra', '-Werror', '-Wl,--gc-sections']
            if probe == 'census':
                args += ['-DCENSUS', '-Wno-return-type',
                         WRAP + ',--wrap=free,--wrap=memcpy,--wrap=memmove,--wrap=asprintf,--wrap=__getdelim']
            exe = path/('retention-' + probe)
            sp.run([*args, HERE/'retention.c', 'kernel.o', 'host.o', '-pthread',
                    '-ldl', '-lsqlite3', '-lm', '-o', exe], cwd=path, check=True)
            for name, case, *_ in systems.CASES:
                if case not in CASES:
                    continue
                n, rounds = CASES[case]
                want = systems.expected(case, n, SEED)
                run = sp.check_output([exe, *map(str, (case, n, SEED, want, rounds))],
                                      cwd=path, text=True, timeout=180)
                data = [dict(zip(('round', *fields), map(int, line.split()), strict=True))
                        for line in run.splitlines()]
                assert data[0]['round'] == 0 and data[-1]['round'] == rounds
                out.append(dict(lang=lang, probe=probe, workload=name, n=n, checksum=want,
                                seed=SEED, executable=digest(exe), samples=data))
                print(lang, name, probe, data[-1], flush=True)
    return out


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--id', default='main')
    args = p.parse_args()
    dest = LAB/args.id
    with (LAB/'measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        meta = json.loads((dest/'timing.json').read_bytes())['metadata']
        os.sched_setaffinity(0, meta['args']['cpus'])
        data = series(dest)
        with (dest/'retention.json.gz').open('xb') as f:
            f.write(gzip.compress(json.dumps(data, separators=(',', ':')).encode(), mtime=0))
