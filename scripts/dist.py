#!/usr/bin/env python3
"""Bundle already-built compilers. No downloads, installs or publication."""
import argparse
import hashlib
from pathlib import Path
import posixpath
import re
import subprocess
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['package']['version']
dist = root / 'target/dist'
profiles = {
    'linux-x64': ('release/tep', 'x86-64', 'install.sh'),
    'macos-arm64': ('aarch64-apple-darwin/release/tep', 'Mach-O 64-bit arm64', 'install.sh'),
    'windows-x64': ('x86_64-pc-windows-gnu/release/tep.exe', 'PE32+ executable', 'install.ps1'),
}

def handbook_links(entries):
    """Resolve local Markdown file references relative to their location in the ZIP."""
    links = set()
    for name, path in entries.items():
        if not name.endswith('.md'):
            continue
        for link in re.findall(r'\]\(([^)]+)\)', path.read_text(encoding='utf-8')):
            target = link.partition('#')[0]
            if target and ':' not in target:
                links.add(posixpath.normpath(posixpath.join(posixpath.dirname(name), target)))
    return links


def package(profile):
    binary, magic, installer = profiles[profile]
    compiler = root / 'target' / binary
    identity = subprocess.check_output(['file', '-b', compiler], text=True)
    if magic not in identity or (profile == 'linux-x64' and not identity.startswith('ELF 64-bit')) or (
            profile == 'windows-x64' and 'x86-64' not in identity):
        raise ValueError(f'{profile} received {identity}')
    if profile == 'linux-x64':
        if subprocess.check_output([compiler, 'version'], text=True).strip() != 'tep ' + version:
            raise ValueError('rebuild the native compiler')
    evidence = 'Linux host build' if profile == 'linux-x64' else 'Cross-compiled on Linux. Native operation unverified.'
    entries = {
        compiler.name: compiler,
        installer: root / 'distribution' / installer,
        'tep.vsix': root / 'editors/vscode/tep.vsix',
        'handbook/README.md': root / 'README.md',
        'handbook/PROGRESS.md': root / 'PROGRESS.md',
        'handbook/IMPLEMENTATION.md': root / 'IMPLEMENTATION.md',
        'handbook/CHANGELOG.md': root / 'CHANGELOG.md',
        'BUILD.txt': f'tep {version} {profile}\n{evidence}\nSee handbook/docs/tools/install.md\n'.encode(),
    }
    # Keep generated outputs, local caches and editor node_modules out of the handbook.
    for folder in ('docs', 'examples', 'benchmarks', 'tests', 'distribution'):
        for doc in (root / folder).rglob('*'):
            relative = doc.relative_to(root)
            if 'build' in relative.parts or doc.is_symlink() or not doc.is_file():
                continue
            bench_source = (relative.parts[:2] == ('benchmarks', 'v09')
                            and doc.suffix in {'.py', '.rs', '.csv', '.gz', '.sh', '.cjs', '.patch'})
            if bench_source or doc.suffix in {'.md', '.tep', '.toml', '.lock', '.txt', '.mjs', '.js',
                              '.c', '.h', '.S', '.s', '.ld', '.cfg', '.json', '.html'}:
                entries['handbook/' + str(relative)] = doc
    # Include the implementation files cited by the handbook. Enumerate the
    # permitted source trees rather than opening paths from Markdown.
    links = handbook_links(entries)
    for folder in ('compiler', 'runtime', 'scripts', 'tools/tep', 'library', 'benchmarks'):
        for path in (root / folder).rglob('*'):
            key = 'handbook/' + path.relative_to(root).as_posix()
            if (key in links and path.suffix in {'.c', '.inc', '.py', '.rs', '.tep'}
                    and not path.is_symlink() and path.is_file()):
                entries[key] = path
    for item in ('runtime/sort.inc', 'tests/runtime/text_differential.py', 'tests/runtime/fast_text.py',
                 'tests/runtime/http_frames.py', 'tests/runtime/buffered_spans.py',
                 '.github/workflows/portability.yml', 'editors/vscode/tep.vsix',
                 'examples/apps/taskapi/integration_test.py',
                 'editors/vscode/README.md', 'tools/tep/src/printers.py', 'editors/tep.tmLanguage.json'):
        entries['handbook/' + item] = root / item
    for name in ['index.html', 'worker.js', 'app.js', 'tep-playground.wasm']:
        entries['playground/' + name] = root / 'target/playground' / name
    stem = f'tep-{version}-{profile}'
    archive = dist / f'{stem}.zip'
    with zipfile.ZipFile(archive.with_suffix('.tmp'), 'w') as out:
        for name, path in sorted(entries.items()):
            info = zipfile.ZipInfo(f'{stem}/{name}')
            info.create_system = 3
            info.external_attr = (0o100755 if name in (compiler.name, installer) else 0o100644) << 16
            content = path if isinstance(path, bytes) else path.read_bytes()
            out.writestr(info, content, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    archive.with_suffix('.tmp').replace(archive)
    with zipfile.ZipFile(archive) as check:
        if check.testzip() is not None:
            raise ValueError('bad ZIP checksum')
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix('.zip.sha256').write_text(f'{digest}  {archive.name}\n')
    print(archive, evidence)

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profiles', choices=profiles, nargs='+')
    dist.mkdir(parents=True, exist_ok=True)
    for item in parser.parse_args().profiles:
        package(item)
