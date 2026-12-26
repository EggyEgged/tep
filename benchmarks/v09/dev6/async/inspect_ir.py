"""Record available async functions, static atomic sites, calls and allocations."""
import argparse
import gzip
import json
from pathlib import Path
import re
import subprocess as sp

from study import WORK, ROOT, LAB, FLAGS


def inspect(version):
    path = WORK/('app-'+version)
    source = ROOT if version == 'dev6' else LAB/'base'
    llvm = path/'host.ll'
    sp.run(['clang', *FLAGS, '-S', '-emit-llvm', source/'runtime/host.c', '-o', llvm], check=True)
    sp.run(['opt', '-passes=verify', '-disable-output', llvm], check=True)
    data = {}
    for file in ('kernel', 'host'):
        ir = (path/(file+'.ll')).read_text()
        asm = sp.check_output(['objdump', '-dr', path/(file+'.o')], text=True)
        (path/(file+'.s')).write_text(asm)
        functions = dict(re.findall(r'^\w+ <([^>]+)>:\n(.*?)(?=\n\n|\Z)', asm, re.M | re.S))
        for name, body in re.findall(r'^define [^\n@]*@([^ (]+)[^\n]*\{\n(.*?)^\}', ir, re.M | re.S):
            if not name.startswith(('tep_async_', 'tep_rt_async_', 'tep.__poll_', 'tep.__drop_')):
                continue
            machine = functions.get(name)
            data[name] = dict(
                calls=re.findall(r'\bcall [^\n@]*?@([^.\s(][^ (]*)\(', body),
                atomic=len(re.findall(r'\b(?:atomicrmw|cmpxchg|load atomic|store atomic)\b', body)),
                lock_prefixes=None if machine is None else len(re.findall(r'\block ', machine)),
                xchg_memory=None if machine is None else len(re.findall(r'\bxchg\w*\s+.*\(', machine)),
                insns=None if machine is None else len(re.findall(r'^\s+\w+:\s+(?:[a-f0-9]{2} )+\s+[a-z]', machine, re.M)),
            )
    return data


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, default=WORK/'async-ir.json.gz')
    args = p.parse_args()
    data = {version: inspect(version) for version in ('dev5', 'dev6')}
    args.output.write_bytes(gzip.compress(json.dumps(data, separators=(',', ':')).encode(), mtime=0))
    for version, rows in data.items():
        print(version, len(rows), rows['tep_rt_async_yield'])
