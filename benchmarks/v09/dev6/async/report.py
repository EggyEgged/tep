"""Render the complete async scheduler and reactor ledger from raw JSON."""
import argparse
import gzip
import json
import math
from pathlib import Path
from statistics import median
from study import LANGS, WORK, expected


def load(path):
    with gzip.open(path, 'rb') as f:
        return json.load(f)


def interval(xs):
    # Exact sign interval. For n=20 this is [X5, X16], coverage 98.82%.
    assert len(xs) == 20
    xs = sorted(xs)
    return xs[4], xs[15]


def speedup(before, after):
    ratios = [a / b for a,b in zip(before,after,strict=True)]
    low, high = interval(ratios)
    return f'{median(ratios):.3f} [{low:.3f}, {high:.3f}]'


def verdict(before, after):
    low, high = interval([a / b for a,b in zip(before,after,strict=True)])
    if low > 1:
        return 'W'
    if high < 1:
        return 'L'
    return '?'


def vector(row, lang, key='ns'):
    return [t[key] for t in row['results'][lang]['trials']]


def label(row):
    return f"{row['name']} {row['batches']} × {row['n']}"


def retry_rates(rows):
    print('\n## Scaling for a fresh page of 512 retry jobs\n')
    print('Rates are descriptive medians of samples. Jobs/s uses the timed invocation. '
          'Jobs/s per MiB divides that rate by peak process RSS. CPU seconds include '
          'the full child process and its worker threads, so CPU throughput includes '
          'the jobs in both warmups too. Cores divides child CPU time by process '
          'elapsed time. Switches include the two warmups. Scaling divides the median '
          'one-worker time by the median time at the stated count. Efficiency divides '
          'scaling by the worker count, excluding extra driver and reactor threads. '
          'The zero-worker case has its own execution model.\n')
    print('| Workers | Build | Jobs/s | Jobs/s per MiB | Jobs per CPU second | Cores | '
          'Voluntary switches | Scaling | Efficiency |')
    print('|---:|---|' + '---:|' * 7)
    selected = {r['workers']: r for r in rows
                if r['name'] == 'retry-jobs' and r['n'] == 512 and r['batches'] == 1}
    for workers, r in selected.items():
        for k in LANGS:
            trials = r['results'][k]['trials']
            jobs = r['n']
            rate = median(jobs*1e9/t['ns'] for t in trials)
            per_mib = median(jobs*1e9*1024/t['ns']/t['rss_kib'] for t in trials)
            seconds = [(t['user_us'] + t['system_us'])/1e6 for t in trials]
            per_cpu = median(3*jobs/s for s in seconds)
            cores = median(s*1e9/t['process_ns'] for t,s in zip(trials,seconds,strict=True))
            switches = median(vector(r,k,'voluntary'))
            scaling = '— | —'
            if workers:
                speed = median(vector(selected[1],k)) / median(vector(r,k))
                scaling = f'{speed:.2f}× | {speed/workers:.1%}'
            print(f'| {workers} | {k} | {rate:,.0f} | {per_mib:,.0f} | {per_cpu:,.0f} | '
                  f'{cores:.2f} | {switches:,.1f} | {scaling} |')


def main(raw):
    data = load(raw/'async.json.gz')
    assert tuple(data['languages']) == LANGS
    for row in data['rows']:
        assert row['checksum'] == expected(row['spec'], row['n'], row['seed'])
        order = row['order']
        assert len(order) == 20*len(LANGS)
        assert all(sorted(order[i:i+5]) == list('01234') for i in range(0,len(order),5))
        for k in LANGS:
            assert len(vector(row,k)) == 20 and min(vector(row,k)) > 0
    for row in data['reactor']:
        assert len(row['order']) == 20
        for a,b in zip(*row['trials'].values(),strict=True):
            assert a['checksum'] == b['checksum']
    print('# Async scheduling and event dispatch\n')
    print('Each row uses 20 shuffled rounds on one host. Times are medians in µs per full '
          'invocation, including runtime creation and teardown. Workers 0 selects the '
          'current thread. Seed 1907 marks the separate replay. The last column compares '
          'paired dev.5 / dev.6 times with a 98.82% sign interval.\n')
    print('| Work | Workers | Seed | dev.5 | dev.6 | GCC | Clang | Tokio | Ratio [low, high] |')
    print('|---|---:|---:|---:|---:|---:|---:|---:|---:|')
    for r in data['rows']:
        times = ' | '.join(f'{median(vector(r,k))/1000:.2f}' for k in LANGS)
        print(f"| {label(r)} | {r['workers']} | {r['seed']} | {times} | "
              f"{speedup(vector(r,'dev5'), vector(r,'dev6'))} |")
    print('\n## Time and memory by workload\n')
    print('These are diagnostics. The full supplemental scoreboard uses separate 99% '
          'median intervals. Here W and L require the paired interval to exclude 1. Each question mark '
          'denotes an unresolved comparison. Dashes exclude idle sleeps and the two '
          'specialized C no-peer yield bounds. Intervals are per comparison. '
          'Concurrent heap observations are one independent census each. '
          'The last columns show peak requested live bytes, retained bytes, '
          'allocation calls and median peak RSS in KiB.\n')
    print('| Work | Workers | Seed | vs dev.5 | vs GCC | vs Clang | vs Tokio | dev.5 live | dev.6 live | GCC live | Clang live | Tokio live | dev.6 retained | dev.6 calls | dev.5 RSS | dev.6 RSS |')
    print('|---|'+'---:|'*15)
    for r in data['rows']:
        vs = []
        heaps = []
        for k in LANGS:
            sample = r['results'][k]['heap']
            heaps.append('n/a' if sample['unknown_frees'] else f"{sample['peak_live']:,}")
            if k == 'dev6':
                continue
            if r['name'] == 'idle' or (r['name'] == 'direct-yield' and k in ('gcc', 'clang')):
                vs.append('—')
            else:
                vs.append(verdict(vector(r,k),vector(r,'dev6')))
        own = r['results']['dev6']['heap']
        values = vs+heaps+[str(own['retained_live']),str(own['allocations'])]
        values += [f"{median(vector(r,k,'rss_kib')):.0f}" for k in ('dev5', 'dev6')]
        print(f"| {label(r)} | {r['workers']} | {r['seed']} | {' | '.join(values)} |")
    retry_rates(data['rows'])
    print('\n## Readiness dispatch\n')
    print('Median ns per ready socket, one byte per socketpair in every round. Direct '
          'lookup is independent. Transport includes write, dispatch, readiness '
          'consumption and read. Setup and teardown are outside the timing.\n')
    print('| Sockets | Phase | dev.5 | dev.6 | Ratio [low, high] |')
    print('|---:|---|---:|---:|---:|')
    for r in data['reactor']:
        for field in ('lookup_ns','dispatch_ns','transport_ns'):
            a,b = [[t[field]/(r['n']*r['rounds']) for t in r['trials'][k]] for k in ('dev5','dev6')]
            print(f"| {r['n']} | {field[:-3]} | {median(a):.1f} | {median(b):.1f} | {speedup(a,b)} |")

    study = load(raw/'async-fairness.json.gz')
    print('\n## Task progress and idle CPU\n')
    print('The instrumented C probe submits 2,048 tasks per batch with 1–8 yields per task. '
          'Latency runs from submission through the last poll. Quantiles pool the last '
          'batch from ten process runs for each short probe. The 512-batch retention run '
          'is one diagnostic per build. The largest gap includes first-poll delay. '
          'CPU usage covers a 50 ms idle sleep. RSS is in KiB before submissions, '
          'after one batch, after the final batch and after shutdown.\n')
    print('| Workers | Batches | Build | p50 µs | p95 µs | p99 µs | p99.9 µs | Max gap µs | Idle CPU µs | RSS KiB |')
    print('|---:|---:|---|---:|---:|---:|---:|---:|---:|---|')
    for workers,rounds in [(0,8),(4,8),(0,512)]:
        for lang in ('dev5','dev6'):
            rows = [r for r in study['rows'] if (r['workers'],r['rounds'],r['lang']) == (workers,rounds,lang)]
            xs = sorted(t for r in rows for t in r['latency_ns'])
            values = [xs[math.ceil(q*len(xs))-1] for q in (.5,.95,.99,.999)]
            values += [max(max(r['max_gap_ns']) for r in rows),median(r['idle_cpu_ns'] for r in rows)]
            rss = ' / '.join(str(int(median(r['rss_kib'][i] for r in rows))) for i in range(4))
            print(f"| {workers} | {rounds} | {lang} | "+
                  ' | '.join(f'{v/1000:.2f}' for v in values)+f" | {rss} |")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('raw', type=Path, nargs='?', default=WORK)
    main(parser.parse_args().raw)
