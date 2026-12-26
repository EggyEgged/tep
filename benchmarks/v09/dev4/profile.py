"""Run the existing private-edit fixture through the profile-enabled release driver."""
import fcntl
import json
import os
from pathlib import Path
import subprocess as sp
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE.parent / d) for d in ('dev2', 'harness', 'datasets')]
from competition import project_files, write_sources
from competition_sources import sources

driver = ROOT / 'target/dev4/profile/release/tep'
records = []
with (ROOT / 'target/v09/.timing').open('a') as lock, TemporaryDirectory() as tmp:
    fcntl.flock(lock, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [4])
    lab = Path(tmp)
    os.environ.update(TEP_HOME=str(lab / 'home'), XDG_CACHE_HOME=str(lab / 'cache'),
                      TEP_PROFILE=str(lab / 'phases.json'))
    for i in range(22):
        project = lab / str(i)
        project.mkdir()
        for edit in ('initial', 'private'):
            files, expected = sources('arithmetic', 'tep', 1, (edit,))
            write_sources(project, files)
            write_sources(project, project_files('arithmetic', 'tep', 1, files, False))
            sp.run([driver, 'build', '--offline', '-o', 'trial'], cwd=project, check=True)
            if sp.check_output([project / 'trial']) != expected:
                raise ValueError('private edit mismatch')
        if i >= 2:
            records.append(json.loads((lab / 'phases.json').read_text()))
print(json.dumps(records))
