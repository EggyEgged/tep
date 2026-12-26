"""Collect the local, successful validation and the raw measurements for publication."""
import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil

from matrix import LAB, ROOT, digest
from scores import RAW, read, validate


def encode(name, data):
    data = json.dumps(data, separators=(',', ':'), allow_nan=False).encode()
    (RAW/(name+'.json.gz')).write_bytes(gzip.compress(data, mtime=0))


def copy_measurements(main, apps):
    for key in ('raw', 'layouts', 'diagnostics', 'replay', 'retention', 'latency'):
        shutil.copyfile(main/(key+'.json.gz'), RAW/(key+'.json.gz'))
    for key in ('workers', 'heldout', 'taskapi', 'taskapi-native', 'app-heap', 'app-recheck'):
        shutil.copyfile(apps/(key+'.json.gz'), RAW/(key+'.json.gz'))
    if (LAB/'identical.json').exists():
        shutil.copyfile(LAB/'identical.json', RAW/'identical.json')
    encode('encoding', {k: json.loads((apps/(k+'.json')).read_bytes())
                        for k in ('dev5', 'tep', 'encode') if (apps/(k+'.json')).is_file()})


def validation(d):
    def log(key):
        return (d/(key+'.log')).read_text().replace(str(ROOT),'.').replace(str(Path.home()),'~')

    def tests(key):
        results = re.findall(r'test result: ok. (\d+) passed; (\d+) failed; (\d+) ignored;', log(key))
        return dict(zip(('passed','failed','ignored'), (sum(map(int, xs)) for xs in zip(*results))))

    pairs = re.findall(r' (\S+) rc=(\d+)', (d/'status').read_text())
    status = {k: int(rc) for k, rc in pairs}
    assert len(pairs) == len(status) == 46 and not any(status.values())
    assert tests('debug') == tests('release') and tests('debug')['passed'] > 0
    assert 'Installed 0.9.0-dev.6' in log('wine') and 'Hello, world!' in log('wine')
    assert 'Verified tep activation' in log('editor-host')
    assert 'Offline dashboard navigation, comparisons and mobile width passed' in log('dashboard')
    logs = {k: log(k) for k in status if k != 'wine'}
    for key in ('dashboard', 'models', 'scoring'):
        logs[key] = log(key)
    logs['editor-host'] = [line for line in log('editor-host').splitlines()
                           if 'Verified tep activation' in line or 'Exit code' in line]
    logs['wine'] = [line for line in log('wine').splitlines()
                    if line.startswith(('tep ', '42', 'Installed ', '0.9.0-dev.6', 'Hello, world!'))]
    encode('validation-logs', logs)
    encode('edits', json.loads((d/'edits.json').read_bytes()))
    data = read('raw')
    validate(data)
    meta = data['metadata']
    record = dict(host=meta['host'], compiler=meta['compilers']['tep'],
                  product_sources_sha256=meta['product_sources_sha256'],
                  snapshot_manifest_sha256=digest(LAB/'base.sha256'),
                  debug=tests('debug'), release=tests('release'), first_pass_exit_codes=status,
                  followup={k: logs[k] for k in ['editor-host','dashboard','models','scoring','wine']},
                  targets=[line.split()[0] for line in log('release_objects').splitlines()],
                  native='Linux x86-64. WASI and browser modules ran in local engines.',
                  emulated=['QEMU aarch64, armv7, i686 and riscv64 Linux',
                            'QEMU kernel and board harnesses', 'Windows x64 driver smoke in Wine'],
                  cross_builds={'Windows x64':'GNU linker option warnings. Native operation unverified.',
                                'macOS arm64':'SDK discovery warning. Cross-linked only.'},
                  cli_and_numbers=json.loads(log('appcheck')), formatting=json.loads(log('numcheck')),
                  differential_programs=log('differential').count('matched '),
                  sanitizer=log('sanitize').strip().splitlines()[-10:],
                  kernel_sanitizer=log('kernels').splitlines()[-1],
                  concurrency=log('concurrency').splitlines()[-1], matrix_oracles=data['checks'])
    if (d/'interrupted/status').exists():
        record['interrupted_after_completed'] = (d/'interrupted/status').read_text().count('rc=0')
        record['validation_note'] = ('The shell was interrupted after 30 successful checks. '
                                      'The remaining 16 commands were restarted in full.')
    assert len(record['targets']) == 17
    assert record['compiler']['sha256'] == digest(ROOT/'target/release/tep')
    (RAW/'validation.json').write_text(json.dumps(record, indent=2)+'\n')


def checksums():
    lines = []
    for path in sorted(RAW.rglob("*")):
        if path.is_file() and path.name != 'SHA256SUMS.txt':
            lines.append(f'{sha256(path.read_bytes()).hexdigest()}  {path.relative_to(RAW)}')
    (RAW/'SHA256SUMS.txt').write_text('\n'.join(lines)+'\n')


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('action', choices=['collect','verify'])
    p.add_argument('--id', default='main')
    p.add_argument('--apps', default='application-run')
    p.add_argument('--validation', type=Path, default=LAB/'validation')
    args = p.parse_args()
    RAW.mkdir(exist_ok=True)
    if args.action == 'collect':
        copy_measurements(LAB/args.id, LAB/args.apps)
    else:
        validation(args.validation)
        checksums()
