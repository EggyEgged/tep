"""Verify the three ZIPs against local binaries, data and documentation."""
import hashlib
import json
from pathlib import Path
import posixpath
import re
import subprocess as sp
import sys
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT/'scripts'))
from dist import dist, profiles, version


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_links(z):
    """Check the actual packaged handbook, including links to implementation files."""
    names = set(z.namelist())
    targets = names | {str(p) for n in names for p in Path(n).parents}
    count = 0
    for name in sorted(names):
        if not name.endswith('.md'):
            continue
        for url in re.findall(r'\]\(([^)]+)\)', z.read(name).decode('utf-8')):
            path = url.partition('#')[0]
            if not path or ':' in path:
                continue
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), path))
            assert target in targets, (name, url)
            count += 1
    return count


def check(name, binary, installer):
    stem = f'tep-{version}-{name}'
    archive = dist/(stem+'.zip')
    digest, filename = (dist/(stem+'.zip.sha256')).read_text().split()
    assert digest == sha(archive) and filename == archive.name
    driver = ROOT/'target'/binary
    docs = ['docs/performance/'+doc+'.md' for doc in
            ('DEV6','ASYNC6','CONCURRENCY','NETWORKING','MEMORY','OPTIMIZATION_PLAN')]
    suite = 'benchmarks/v09/'
    folder = suite+'results/linux-x64-dev6/'
    docs += [suite+'reports/linux-x64-dev6/'+doc for doc in
             ('index.html','REPORT.md','REGRESSIONS.md','SUPPLEMENT.md','SYNC.md','ASYNC.md')]
    docs += [folder+'SHA256SUMS.txt',folder+'validation.json',suite+'dev6/apps/tasks.py',
             'tests/runtime/http_frames.py','tests/runtime/buffered_spans.py']
    with ZipFile(archive) as z:
        paths = z.namelist()
        assert len(paths)==len(set(paths))
        assert all(n.startswith(stem+'/') and '..' not in Path(n).parts for n in paths)
        assert z.testzip() is None
        links = check_links(z)
        assert z.read(stem+'/'+driver.name)==driver.read_bytes()
        assert z.read(stem+'/'+installer)==(ROOT/'distribution'/installer).read_bytes()
        for path in docs:
            assert z.read(stem+'/handbook/'+path)==(ROOT/path).read_bytes(),path
        for line in (ROOT/folder/'SHA256SUMS.txt').read_text().splitlines():
            expected, payload = line.split(maxsplit=1)
            assert hashlib.sha256(z.read(stem+'/handbook/'+folder+payload)).hexdigest()==expected,payload
        assert z.read(stem+'/tep.vsix')==(ROOT/'editors/vscode/tep.vsix').read_bytes()
        for item in ('index.html','worker.js','app.js','tep-playground.wasm'):
            assert z.read(stem+'/playground/'+item)==(ROOT/'target/playground'/item).read_bytes()
    return dict(name=filename,bytes=archive.stat().st_size,sha256=digest,entries=len(paths),
                driver_sha256=sha(driver),installer=installer,local_links=links)


if __name__=='__main__':
    assert version=='0.9.0-dev.6'
    outputs = [check(k, v[0], v[2]) for k,v in profiles.items()]
    trial = sp.check_output(['bash','scripts/test-dist.sh'],cwd=ROOT,text=True)
    evidence = dict(packages=outputs,crc=True,checksums=True,verified_payloads=True,
                    linux_installer='Passed temporary installation, doctor, project, test, build, run, uninstall',
                    windows='Matched the Wine-tested Windows driver. No native installation test.',
                    macos='Cross-linked binary verified. No native installation test.')
    (dist/f'tep-{version}-verification.json').write_text(json.dumps(evidence,indent=2)+'\n')
    print(trial)
    print(json.dumps(evidence,indent=2))
