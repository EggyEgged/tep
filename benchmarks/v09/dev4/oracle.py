"""Run final release async links through boundaries and randomized sizes."""
import argparse
import fcntl
import json
import random
import subprocess as sp

from study import ROOT

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--id', default='main')
dest = ROOT / 'target/dev4' / p.parse_args().id
rng = random.Random(32757)
seen = []
sizes = [0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129,
         256, 512, 1024, 2048, 4096]
with (ROOT / 'target/v09/.timing').open('a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    for i in (20, 10, 11):
        for n in sizes + [rng.randrange(1024) for _ in range(48)]:
            seed = rng.randrange(10000)
            args = [str(v) for v in (i, n, seed, sum(range(seed, seed + n)), 1)]
            for profile in ('portable', 'native'):
                folder = dest / (profile + '-systems')
                counts = [list(map(int, sp.check_output([folder / lang / 'alloc', *args],
                                                        timeout=10).split())) for lang in ('dev3', 'tep')]
                seen.append([profile, i, n, seed, *counts])
                if i == 20:
                    assert counts[1][0] == 3 and counts[0][0] == n + 5, counts
print(json.dumps(seen))
