#!/usr/bin/env python3
"""Trusted local end-to-end exercise. No external registry or global installation."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
import time
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / 'examples/ecosystem'
COMPILER = Path(os.environ.get('TEP', ROOT / 'target/release/tep')).resolve()


def diagnostics(tep, env, app):
    file = app / 'src/main.tep'
    text = file.read_text()
    def frame(method, params, number=None):
        obj = dict(jsonrpc='2.0', method=method, params=params)
        if number is not None:
            obj['id'] = number
        data = json.dumps(obj).encode()
        return f'Content-Length: {len(data)}\r\n\r\n'.encode() + data
    request = frame('initialize', {'rootUri':app.as_uri()}, 1)
    request += frame('initialized', {})
    request += frame('textDocument/didOpen', {'textDocument':{
        'uri':file.as_uri(), 'version':1, 'languageId':'tep',
        'text':text.replace('print(', 'missing_function(')}})
    request += frame('shutdown', None, 2) + frame('exit', None)
    reply = sp.run([tep,'lsp'], input=request, stdout=sp.PIPE, env=env, cwd=app,
                   check=True, timeout=30).stdout
    assert b'publishDiagnostics' in reply and b'missing_function' in reply
    assert file.read_text() == text
    print('Unsaved editor diagnostic passed')


def watch(tep, env, app):
    file = app / 'src/main.tep'
    original = file.read_text()
    log = app / 'watch.log'
    for command in [['watch'], ['test', '--watch']]:
        with log.open('wb') as output, sp.Popen(
                [tep, *command], cwd=app, env=env, stdout=output, stderr=sp.STDOUT) as proc:
            try:
                for iteration in range(3):
                    if iteration:
                        file.write_text(original + ('\nfn broken(:\n' if iteration == 1 else ''))
                    deadline = time.monotonic() + 45
                    while True:
                        result = log.read_text()
                        if result.count('Watching sources') > iteration:
                            break
                        if proc.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError(f'{command}: {result}')
                        time.sleep(0.1)
                    section = result.split('Watching sources')[-2]
                    assert ('Exited 0' in section) == (iteration != 1), section
                    if iteration == 1:
                        assert 'error' in section.lower(), section
            finally:
                proc.terminate()
                file.write_text(original)
    log.unlink()
    print('Build and test watchers detected edits and recovered from syntax errors')


def demo(work, keep=False):
    home = work / 'prefix'
    env = dict(os.environ, TEP_HOME=str(home), TEP_REGISTRY=str(work/'registry'),
               XDG_CACHE_HOME=str(work/'cache'))
    env.pop('TEP_TOKEN',None)
    tep = COMPILER
    def run(*args, cwd=work, token=None, stdin=None):
        result = sp.run([tep,*args], env=env if not token else dict(env,TEP_TOKEN=token),
                        cwd=cwd, text=True, input=stdin, stdout=sp.PIPE, timeout=90, check=True)
        return result.stdout.strip()
    version = run('version').split()[1]
    run('toolchain','install',version)
    tep = home/'bin/tep'
    print(run('doctor'))
    run('toolchain','install','experimental')
    run('toolchain','use','experimental')
    run('toolchain','rollback')
    run('toolchain','verify')
    run('target','add','aarch64-unknown-linux-gnu')
    owner = run('registry','init')
    for name in ['temperatures','weather']:
        folder = work/name
        shutil.copytree(EXAMPLES/name,folder,ignore=shutil.ignore_patterns('build','tep.lock'))
        run('test',cwd=folder)
        run('test','--doc',cwd=folder)
        run('publish','--dry-run',cwd=folder)
        run('publish',cwd=folder,token=owner)
        print(run('info',name))
    for app,dep,expected in [('convert','temperatures','212'), ('station','weather','20 C / 68 F')]:
        folder = work/app
        run('new',app)
        run('add',dep,cwd=folder)
        shutil.copyfile(EXAMPLES/app/'src/main.tep',folder/'src/main.tep')
        run('fmt',cwd=folder)
        run('fmt','--check',cwd=folder)
        print(run('tree',cwd=folder))
        print(run('test','--coverage','--frozen',cwd=folder))
        assert run('run','--frozen',cwd=folder)==expected
    app = work/'station'
    diagnostics(tep,env,app)
    watch(tep,env,app)
    output = run('debug',cwd=app,stdin='break main.tep:9\nrun\nprint temperature\ncontinue\nquit\n')
    assert '$1 = 20' in output and '20 C / 68 F' in output, output
    print('GDB inspected the application reading')
    run('doc','--versioned',cwd=app)
    assert (app/'build/doc/0.1.0/deps/weather-0.2.1.html').exists()
    with sp.Popen([tep,'doc','--serve'],cwd=app,env=env,text=True,stdout=sp.PIPE) as proc:
        try:
            index = proc.stdout.readline().strip()
            url = proc.stdout.readline().strip()
            assert url.startswith('http://127.0.0.1:') and index.endswith('index.html')
            with urlopen(url,timeout=5) as page:
                assert b'reading' in page.read()
        finally:
            proc.terminate()
    run('build','--target','aarch64-unknown-linux-gnu','--emit','obj',cwd=app)
    run('target','remove','aarch64-unknown-linux-gnu')
    run('build','--release','--reproducible','--frozen',cwd=app)
    exe = app/'build/x86_64-pc-linux-gnu/release/bin/station'
    assert sp.check_output([exe],text=True).strip()==expected
    archive=run('package',cwd=app).split(maxsplit=1)
    run('unpack',archive[1],'delivery','--checksum',archive[0])
    assert run('run',cwd=work/'delivery')==expected
    run('vendor','--frozen',cwd=app)
    (work/'registry').rename(work/'registry-away')
    (home/'cache').rename(work/'cache-away')
    assert run('run','--frozen',cwd=app)==expected
    if keep:
        (work/'registry-away').rename(work/'registry')
        (work/'cache-away').rename(home/'cache')
        assert run('run','--frozen',cwd=work/'delivery')==expected
        print('Docs, cross object, release, local distribution and offline vendoring passed')
        print('Kept projects, prefix and sample registry in', work)
        print('The temporary publisher token has been discarded.')
        return
    run('toolchain','uninstall')
    assert not tep.exists()
    print('Docs, cross object, release, local distribution, offline vendoring and uninstall passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--keep', type=Path, metavar='NEW_DIRECTORY',
                        help='keep the example registry, installation and projects')
    args = parser.parse_args()
    if args.keep:
        args.keep.mkdir(mode=0o700, parents=True, exist_ok=False)
        demo(args.keep.resolve(), keep=True)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            demo(Path(tmp).resolve())
