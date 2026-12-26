"""Capture exact IR and disassembly excerpts from the five-way study."""
import argparse
import gzip
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[3]


def inspect(folder):
    ir = (folder / 'kernel.ll').read_text()
    frame = next(line for line in ir.splitlines() if line.startswith('%__af_poll__task ='))
    poll = re.search(r'^define [^\n]+@tep\.__poll_poll__task\(.*?^}', ir, re.S | re.M)
    symbols = subprocess.check_output(['nm', '-nS', folder / 'bench'], text=True).splitlines()
    assembly = {}
    for symbol in ('tep_rt_async_rt_block_on', 'tep_rt_async_yield_now_new', 'tep_rt_async_yield',
                   'tep.__poll_poll__task', 'tep_rt_pool_submit'):
        if any(line.endswith(' ' + symbol) for line in symbols):
            assembly[symbol] = subprocess.check_output(
                ['objdump', '-d', '-M', 'intel', '--disassemble=' + symbol, folder / 'bench'], text=True)
    return dict(frame=frame, poll=poll.group(), assembly=assembly)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--id', default='main')
    dest = ROOT / 'target/dev4' / p.parse_args().id
    excerpts = {f'{profile}/{lang}': inspect(dest / f'{profile}-systems' / lang)
                for profile in ('portable', 'native') for lang in ('dev3', 'tep')}
    for key, sample in excerpts.items():
        assert ('@tep_rt_async_yield(' in sample['poll']) == key.endswith('/tep')
    (dest / 'codegen.json.gz').write_bytes(gzip.compress(json.dumps(excerpts).encode(), mtime=0))
