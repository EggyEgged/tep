"""Require identical app images after a compiler change restricted to parallel iterators."""
import argparse
import fcntl
import json
from pathlib import Path
import subprocess as sp
import tempfile

from matrix import HERE, LAB, ROOT, digest


def check(apps, dest):
    driver = ROOT/'target/release/tep'
    records = {}
    products = [
        ('worker', ['--release', HERE/'apps/work.tep'], apps/'work/tep'),
        ('taskapi', ['--release', '--frozen', '--manifest-path',
                     'examples/apps/taskapi/tep.toml'], apps/'taskapi/tep'),
        ('server', [HERE/'net/server.tep', '--release'], LAB/'net/loopback/tep'),
        ('encode', ['--release','--frozen','--manifest-path', LAB/'encode/tep/tep.toml'],
         LAB/'encode/tep/test'),
        ('ordinary',['--release',HERE/'sync/ordinary.tep'],LAB/'sync/dev6-ordinary'),
    ]

    def record(label, new, old):
        records[label] = dict(original=digest(old), rebuilt=digest(new))
        print(label, records[label], flush=True)

    for label, args, measured in products:
        output = dest/label
        sp.run([driver, 'build', *args, '-o', output], check=True)
        record(label, output, measured)
    ir = dest/'kernel.ll'
    with ir.open('wb') as out:
        sp.run([driver, 'build', HERE/'async/scheduler.tep','--release','--lib','--emit','ir'],
               stdout=out, check=True)
    record('scheduler IR', ir, LAB/'async/app-dev6/kernel.ll')
    flags = '-O3 -ffp-contract=off -ffunction-sections -fdata-sections -pthread'.split()
    for obj, source in [('kernel',ir),('host',ROOT/'runtime/host.c')]:
        output = dest/(obj+'.o')
        sp.run(['clang',*flags,'-c',source,'-o',output],check=True)
        record('scheduler '+obj,output,LAB/'async/app-dev6'/output.name)
    assert all(x['original']==x['rebuilt'] for x in records.values())
    return dict(compiler=digest(driver),images=records)


if __name__=='__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--apps',default='application-run')
    p.add_argument('--out',type=Path,default=LAB/'identical.json')
    args = p.parse_args()
    with (LAB/'measure.lock').open('a') as lock, tempfile.TemporaryDirectory() as work:
        fcntl.flock(lock,fcntl.LOCK_EX)
        result = check(LAB/args.apps, Path(work))
    args.out.write_text(json.dumps(result,indent=2)+'\n')
