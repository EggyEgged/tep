"""Rejected line-staging experiment. Also check stdin position after the first failed allocation."""
import argparse
import fcntl
import gzip
import hashlib
import json
import os
import random
import subprocess as sp

from matrix import LAB, ROOT, ORDER, WRAP, digest
from measure import ordered, stats
from study import FIELDS

FAILURE = r'''
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct { unsigned char *p; size_t len, cap; } Line;
extern int tep_rt_read_line(Line *);
void *__wrap_malloc(size_t size) { (void)size; return NULL; }
void *__wrap_realloc(void *p, size_t size) { (void)p; (void)size; return NULL; }
int main(void) {
    Line out;
    if (tep_rt_read_line(&out) != ENOMEM || out.len || out.cap) abort();
    printf("%c\n", fgetc(stdin));
}
'''
STAGE = r'''
int tep_rt_read_line(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    unsigned char local[256];
    size_t used = 0;
    int error = 0;
    for (;;) {
        errno = 0;
        int c = fgetc(stdin);
        if (c == EOF || c == '\n') {
            if (c == EOF && ferror(stdin)) {
                if (errno == EINTR) { clearerr(stdin); continue; }
                error = io_failure();
            }
            if (!error && !out->cap && used) {
                size_t cap = 1;
                while (cap < used) cap *= 2;
                if (!tep_rt_buffer(out, cap, 1)) error = ENOMEM;
                else { memcpy(out->data, local, used); out->len = used; }
            }
            if (!error && c == EOF && !out->len) error = ENODATA;
            if (c == '\n' && out->len && out->data[out->len - 1] == '\r') --out->len;
            break;
        }
        if (used < sizeof local) { local[used++] = (unsigned char)c; continue; }
        if (!out->cap && !tep_rt_append(out, local, used, 1)) { error = ENOMEM; break; }
        unsigned char b = (unsigned char)c;
        if (!tep_rt_append(out, &b, 1, 1)) { error = ENOMEM; break; }
    }
    return finish_bytes(out, 1, error);
}
'''


def run(dest):
    os.sched_setaffinity(0, [4])
    work = dest/'line-probe'
    work.mkdir()
    runtime = ROOT/'runtime'
    code = (runtime/'io.inc').read_text()
    code = code[:code.index('int tep_rt_read_line(')]+STAGE+code[code.index('int tep_rt_input('):]
    host = (runtime/'host.c').read_text().replace('#include "io.inc"', code)
    flags = ['clang', '-O3', '-march=native', '-ffp-contract=off', '-pthread',
             '-ffunction-sections', '-fdata-sections']
    sp.run([*flags, '-I', runtime, '-x', 'c', '-c', '-', '-o', work/'trial.o'], input=host.encode(), check=True)
    root = dest/'extra-apps/native'
    sp.run([*flags, '-c', root/'tep/calc/app.ll', '-o', work/'calc.o'], check=True)
    with gzip.open(dest/'extra-apps/raw.json.gz') as f:
        want = next(r['stdout'] for r in json.load(f)['rows']
                    if r['name'] == 'calc' and r['profile'] == 'native' and r['group'] == 'large')
    text = (root/'calc-64/expressions').read_bytes()
    builds = {}
    for name, obj in [('dev5', root/'tep/host.o'), ('staged', work/'trial.o')]:
        failure = work/(name+'-failure')
        sp.run([*flags, obj, '-Wl,--gc-sections,--wrap=realloc,--wrap=malloc', '-x', 'c', '-', '-lm', '-ldl',
                '-o', failure], input=FAILURE.encode(), check=True)
        next_byte = sp.check_output([failure], input=b'abc\nXYZ\n').decode().strip()
        links = [obj, work/'calc.o', '-Wl,--gc-sections', '-lm', '-ldl']
        sp.run([*flags, *links, '-o', work/name], check=True)
        wrap = WRAP + ',--wrap=free,--wrap=memcpy,--wrap=memmove,--wrap=asprintf,--wrap=__getdelim'
        sp.run([*flags, *links, dest/'app-profile/counter.o', wrap, '-o', work/(name+'-heap')], check=True)
        probe = sp.run([work/(name+'-heap')], input=text, capture_output=True, check=True)
        assert hashlib.sha256(probe.stdout).hexdigest() == want
        builds[name] = dict(next_byte=next_byte, sha256=digest(work/name), ns=[],
                            heap=dict(zip(FIELDS, map(int, probe.stderr.split()), strict=True)))
    assert [s['next_byte'] for s in builds.values()] == ['b', 'X']
    launcher = dest/'extra-apps/start'
    from measure import launch
    order = list(ordered(builds, 22, random.Random(ORDER)))
    for i, k in order:
        ns, _, data = launch(launcher, [work/k], root/'calc-64', root/'calc-64/expressions', expected=None)
        assert hashlib.sha256(data).hexdigest() == want
        if i >= 2:
            builds[k]['ns'].append(ns)
    for k, row in builds.items():
        row['stats'] = stats(row['ns'])
        print(k, row['next_byte'], row['heap']['calls'], row['stats']['median'], row['stats']['ci99'])
    record = dict(cpu=4, order=order, builds=builds, stdout=want)
    (dest/'line-probe.json.gz').write_bytes(gzip.compress(json.dumps(record).encode(), mtime=0))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    with (ROOT/'target/v09/.timing').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(LAB/p.parse_args().id)
