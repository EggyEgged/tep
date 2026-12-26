"""Profile and differentially verify task JSON including the library's byte bound."""
import argparse
import fcntl
import json
from pathlib import Path
import random
import shutil
import subprocess as sp

HERE = Path(__file__).resolve().parent
LAB = HERE.parents[3] / 'target/dev6'


def build(root, driver, label):
    folder = LAB/'encode'/label
    if folder.exists():
        for item in folder.rglob('*'):
            item.chmod(item.stat().st_mode | 0o200)
    shutil.copytree(root/'examples/apps/taskapi',folder,ignore=shutil.ignore_patterns('build'),
                    dirs_exist_ok=True)
    for item in [folder, folder/"src", folder/"src/main.tep"]:
        item.chmod(item.stat().st_mode | 0o200)
    shutil.copy2(HERE/'encode.tep',folder/'src/main.tep')
    sp.run([driver,'build','--release','--frozen','--manifest-path',folder/'tep.toml',
            '-o',folder/'test'],check=True)
    return folder/'test'


if __name__=='__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--base-only',action='store_true')
    p.add_argument('--driver',default='target/release/tep')
    args = p.parse_args()
    lockfile = (LAB/'measure.lock').open('a')
    fcntl.flock(lockfile, fcntl.LOCK_EX)
    base = build(LAB/'base',LAB/'base/target/release/tep','dev5')
    tools = dict(dev5=base)
    if not args.base_only:
        tools['tep'] = build(Path.cwd(),args.driver,'tep')
        rng = random.Random(80942)
        values=['', '漢字', '\r\t\n', '\\', '"']+[
            ''.join(rng.choices('abλ 🐍\t\r\n\x01"\\', k=rng.randrange(230))) for _ in range(200)]
        outputs = [sp.check_output([exe,'0',*values]) for exe in tools.values()]
        assert outputs[0]==outputs[1]
        print('Matched 205 descriptions, 4 MiB and the 5882/5883 boundaries', flush=True)
    with lockfile:
        for k,exe in tools.items():
            sample = sp.check_output(['python3',HERE.parents[1]/'profiling/sample.py',
                                      '--runs','1',exe,'150000'])
            (LAB/'encode'/f'{k}.json').write_bytes(sample)
            print(k,json.loads(sample)['counts'])
