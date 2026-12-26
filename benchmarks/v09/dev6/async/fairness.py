"""Secondary queue progress and retention diagnostics, native Linux."""
import argparse
import gzip
import json
import os
from pathlib import Path
import random
from study import ROOT, LAB, HERE, WORK, FLAGS, run, command, sha
import fcntl


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=WORK/'async-fairness.json.gz')
    args = parser.parse_args()
    programs = {}
    for lang, tree in [('dev5', LAB/'base'), ('dev6', ROOT)]:
        programs[lang] = WORK/('app-'+lang)/'fairness'
        run('clang', *FLAGS, '-I', tree/'runtime', HERE/'fairness.c', '-ldl', '-lm', '-o', programs[lang])
    cpus = sorted(os.sched_getaffinity(0))
    rng = random.Random(312870)
    rows = []
    with (LAB/'measure.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for workers, rounds, trials in [(0, 8, 10), (4, 8, 10), (0, 512, 1)]:
            os.sched_setaffinity(0, cpus if workers else [cpus[min(4, len(cpus)-1)]])
            for trial in range(trials):
                for lang in rng.sample(list(programs), len(programs)):
                    raw = command(programs[lang], 2048, rounds, workers)
                    assert len(raw) == 2048*2 + 7
                    ns, cpu, idle, before, warm, retained, shutdown = raw[-7:]
                    rows.append(dict(workers=workers, lang=lang, rounds=rounds, trial=trial,
                                     ns=ns, cpu_ns=cpu, idle_cpu_ns=idle,
                                     rss_kib=[before, warm, retained, shutdown],
                                     latency_ns=raw[:-7:2], max_gap_ns=raw[1:-7:2]))
    data = dict(cpus=cpus, sha256={k: sha(v) for k,v in programs.items()}, rows=rows)
    args.output.write_bytes(gzip.compress(json.dumps(data, separators=(',', ':')).encode(), mtime=0))


if __name__ == '__main__':
    main()
