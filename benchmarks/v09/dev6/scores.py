"""Verify and publish the dev.6 samples without executing any measured program."""
from collections import Counter
import csv
import gzip
import json
import statistics as st
import sys

from matrix import GROUPS, HERE, LANGS, PROFILES, RSS_MARGIN, SEED
sys.path.insert(0, str(HERE.parent / "dev4"))
from publish import decide as strict, summarize, write_csv, STATES
from measure import stats

RAW = HERE.parent/'results/linux-x64-dev6'
OUT = HERE.parent/'reports/linux-x64-dev6'
CONTROLS = ('gcc', 'clang', 'rust')
RIVALS = {k: [k] for k in LANGS[1:]} | {'best': CONTROLS}
METRICS = ('time', 'heap', 'rss', 'traffic', 'efficient', 'bounded', 'joint', 'resident')
LABELS = dict(zip((*LANGS, 'best'), ('dev.6', 'dev.5', 'dev.4', 'dev.3', 'dev.2', 'dev.1', '0.8',
                                     'GCC', 'Clang', 'Rust', 'Best control'), strict=True))


def read(name):
    with gzip.open(RAW/(name + '.json.gz')) as f:
        return json.load(f)


def decide(results, rivals, metric):
    if metric == 'resident':
        # A separate zero-tolerance guard, independent of allocation accounting.
        outcomes = [strict(results, rivals, m) for m in ('time','rss')]
        for state in ('n/a','loss','open'):
            if state in outcomes:
                return state
        return 'win' if outcomes == ['win','win'] else 'open'
    if metric not in ('efficient', 'bounded'):
        return strict(results, rivals, metric)
    speed = strict(results, rivals, 'time')
    heap = strict(results, rivals, 'heap')
    rss = 'win'
    if metric == 'bounded':
        if any('rss_ci' not in results.get(k, {}) for k in ('tep', *rivals)):
            return 'n/a'
        lo, hi = results['tep']['rss_ci']
        if hi <= min(results[k]['rss_ci'][0] for k in rivals) + RSS_MARGIN:
            rss = 'win'
        elif lo > min(results[k]['rss_ci'][1] for k in rivals) + RSS_MARGIN:
            rss = 'loss'
        else:
            rss = 'open'
    decisions = (speed, heap, rss)
    if 'n/a' in decisions:
        return 'n/a'
    if 'loss' in decisions:
        return 'loss'
    if speed == rss == 'win' and heap in ('win', 'tie'):
        return 'win'
    return 'open'


def summarize_rows(data):
    for row in data['rows']:
        profile, group = row['profile'], row['group']
        results = {}
        for k, sample in row['results'].items():
            build = data.get('builds', {}).get(f'{profile}/{group}/{k}', sample)
            r = summarize(sample, build)
            if not sample.get('rss_kib') or min(sample['rss_kib']) <= 0:
                r.pop('rss_ci', None)
                r.pop('rss', None)
            if 'heap' in sample or 'snapshots' in sample:
                # The extended probe counts transfers of ownership from libc.
                # Preserve the old direct-only census in the raw file.
                r.update(allocations=r['calls'], requested=r['bytes'])
            if row['name'] in ('memory_copy', 'memory_fill'):
                r['logical_GB_s'] = row['n'] * (16 if row['name'] == 'memory_copy' else 8) / r['time']
            if 'usage' in sample:
                for i, key in enumerate(data['metadata']['usage_fields']):
                    r[key] = st.median(x[i] for x in sample['usage'])
                r['cores'] = st.median(1000*(cpu[0]+cpu[1])/wall
                                       for cpu, wall in zip(sample['usage'], sample['wall_ns'], strict=True))
            if 'counters' in sample:
                r['scheduled'] = len(sample['counters'])
            results[k] = r
        scores = {k: {m: decide(results, rivals, m) for m in METRICS} for k, rivals in RIVALS.items()}
        yield dict(group=group, name=row['name'], n=row['n'], profile=profile,
                   results=results, scores=scores)


def timing_panel(group, name, n, profile, observations):
    results = {}
    for k, series in observations.items():
        ns, cold = series
        sample = stats(ns)
        results[k] = dict(time=sample['median'], time_ci=sample['ci99'], cold=st.median(cold),
                          **{m: sample[m] for m in ('p95', 'p99', 'calls_s')})
    scores = {k: {m: decide(results, rivals, m) for m in METRICS} for k, rivals in RIVALS.items()}
    return dict(group=group, name=name, n=n, profile=profile, results=results, scores=scores)


def replay_rows(rows):
    replay = read('replay')
    assert len(replay['rows']) == 516 and replay['rounds'] >= 20
    for r, original in zip(replay['rows'], rows, strict=True):
        assert identify(r) == identify(original) and tuple(r['results']) == LANGS
        assert 1 <= r['seed'] <= 65535 and r['seed'] != SEED
        assert all(len(s['ns']) == replay['rounds'] for s in r['results'].values())
        yield timing_panel('replay', r['name'], r['n'], r['profile'],
                           {k: (s['ns'], s['cold_ns']) for k, s in r['results'].items()})


def validate(data):
    expected = {(profile, name, base * scale): (m, which)
                for m in GROUPS for name, which, base, _ in m.CASES
                for scale in (1, 2, 4) for profile in PROFILES}
    assert len(data['rows']) == len(expected) == 516
    assert data['metadata']['rss_margin_kib'] == RSS_MARGIN
    assert sum(data['checks'].values()) == 86 * 12 * 2 * len(LANGS)
    rounds = data['metadata']['args']['trials']
    assert rounds >= 20
    for row in data['rows']:
        m, which = expected.pop((row['profile'], row['name'], row['n']))
        assert row['seed'] == SEED and row['checksum'] == m.expected(which, row['n'], SEED)
        assert tuple(row['results']) == LANGS
        for name, count in [('order', rounds), ('rss_order', 20)]:
            order = row[name]
            assert len(order) == count*len(LANGS)
            width = len(LANGS)
            assert all(sorted(order[i:i+width]) == list('0123456789') for i in range(0, len(order), width))
        for sample in row['results'].values():
            assert len(sample['ns']) == len(sample['cold_ns']) == rounds
            assert len(sample['rss_kib']) == 20 and len(sample['heap']) == 3
            assert len(sample['usage']) == rounds
            assert min(sample['ns']) > 0
            assert all(h['peak_live'] <= h['peak_usable'] for h in sample['heap'])


def scoreboard(rows, rivals=RIVALS):
    yield '|Measure|Against|Wins|Losses|Ties|Open|Unavailable|'
    yield '|---|---|---:|---:|---:|---:|---:|'
    for m in METRICS:
        for k in rivals:
            counts = Counter(r['scores'][k][m] for r in rows)
            yield f'|{m}|{LABELS[k]}|' + ''.join(f'{counts[s]}|' for s in STATES)


def delta(row, k, m='time'):
    values = row['results']
    x = values['tep'][m]
    y = min(values[j][m] for j in RIVALS[k])
    return y / x if x else None, x - y


def overview(rows):
    yield '|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|'
    yield '|---|---:|---:|---|---|'
    for k in RIVALS:
        ratios, diffs = zip(*(delta(r, k) for r in rows))
        losses = [r for r in rows if r['scores'][k]['time'] == 'loss']
        worst = []
        for m in (0, 1):
            if not losses:
                worst.append('—')
                continue
            row = (min if m == 0 else max)(losses, key=lambda r: delta(r, k)[m])
            ratio, diff = delta(row, k)
            worst.append(f"{row['profile']} {row['name']} {row['n']} ({ratio:.3f}×, {diff/1000:+.3f})")
        yield (f'|{LABELS[k]}|{st.geometric_mean(ratios):.4f}×|{st.median(diffs)/1000:+.3f}|'
               + '|'.join(worst) + '|')


def identify(r):
    return r['profile'], r['name'], r['n']


def gaps(rows):
    # Preserve the old classifications even if the new sample resolves differently.
    with (HERE.parent/'results/linux-x64-dev5/measurements.csv').open() as f:
        previous = {(r['profile'], r['name'], int(r['n'])): r
                    for r in csv.DictReader(f) if r['lang'] == 'tep'}
    with (RAW/'gaps.csv').open('w', newline='') as f:
        writer = csv.writer(f)
        writer.writerow(['profile', 'name', 'n', 'rival', 'old_vs_best_time', 'old_vs_best_heap',
                         'time_ratio', 'delta_ns', 'delta_heap_B', 'delta_RSS_KiB', 'delta_requests',
                         'delta_instructions', 'delta_branch_misses', 'delta_cache_misses', *METRICS])
        for r in rows:
            key = identify(r)
            prev = previous[key]
            for k in RIVALS:
                values = r['results']
                changes = []
                for m in ('heap', 'rss', 'allocations', 'instructions', 'branch_misses', 'cache_misses'):
                    if k == 'best' and m not in ('heap', 'rss'):
                        # For diagnostics use the fastest time control, not an impossible hybrid.
                        others = [min(CONTROLS, key=lambda j: values[j]['time'])]
                    else:
                        others = RIVALS[k]
                    changes.append(values['tep'][m] - min(values[j][m] for j in others)
                                   if all(m in values[j] for j in ('tep', *others)) else None)
                writer.writerow([*key, k, prev['time_vs_best'], prev['heap_vs_best'],
                                 *delta(r, k), *changes, *(r['scores'][k][m] for m in METRICS)])


def main():
    data = read('raw')
    validate(data)
    rows = list(summarize_rows(data))
    OUT.mkdir(parents=True, exist_ok=True)
    write_csv(rows, RAW/'measurements.csv')
    gaps(rows)
    lines = ['# Concurrency and systems results · tep dev.6', '',
             '[Dashboard](index.html) · [Additional studies](SUPPLEMENT.md) · [Adverse results](REGRESSIONS.md) · '
             '[All observations](../../results/linux-x64-dev6/measurements.csv) · '
             '[Pairwise differences](../../results/linux-x64-dev6/gaps.csv) · '
             '[Raw rounds](../../results/linux-x64-dev6/raw.json.gz) · [Method](../../dev6/README.md)', '',
             'Ratios divide the rival median by dev.6. Positive time changes mean slower execution. '
             'Geometric means include unresolved rows. Only interval-separated losses appear in the worst columns. '
             'Best control takes the minimum across GCC, Clang and Rust separately for each metric.', '',
             'Time and RSS use 99% median sign intervals. Heap and cumulative traffic use observed ranges. '
             'Efficient requires faster execution and lower or tied live heap. Bounded adds a demonstrated '
             f'RSS increase of at most {RSS_MARGIN} KiB. Joint requires strictly lower time, live heap and RSS. '
             'Resident requires lower time and strictly lower RSS, irrespective of heap. '
             'A demonstrated disadvantage fails a combined criterion. Missing data take precedence. '
             'Only identical constant allocation ranges count as ties.', '']
    for profile in ('both', *PROFILES):
        selected = [r for r in rows if r['profile'] == profile or profile == 'both']
        lines += [f'## {profile.title()} · {len(selected)} rows', '', *overview(selected), '',
                  *scoreboard(selected), '']
    lines += ['## Per-row decisions', '',
              'Medians in µs. Decisions show time, live heap, RSS and strict joint outcome, in order.', '',
              '|Profile|Kernel|N|' + '|'.join(LABELS[k] for k in LANGS) + '|vs dev.5|vs best|',
              '|---|---|---:|' + '---:|'*len(LANGS) + '---|---|']
    for r in rows:
        times = [f"{r['results'][k]['time']/1000:.3f}" for k in LANGS]
        labels = [' / '.join(r['scores'][k][m] for m in ('time', 'heap', 'rss', 'joint'))
                  for k in ('dev5', 'best')]
        lines.append('|' + '|'.join(map(str, [*identify(r), *times, *labels])) + '|')
    replay = list(replay_rows(rows))
    write_csv(replay, RAW/'replication.csv')
    lines += ['', '## Independent timing replay', '',
              'The same decision rule applies to the new inputs and relinked executables. '
              'The final column counts wins that separated in both runs.', '',
              '|Against|Wins|Losses|Open|Confirmed|',
              '|---|---:|---:|---:|---:|']
    for k in RIVALS:
        decisions = Counter(r['scores'][k]['time'] for r in replay)
        count = sum(a['scores'][k]['time'] == b['scores'][k]['time'] == 'win'
                    for a, b in zip(rows, replay, strict=True))
        lines.append(f"|{LABELS[k]}|{decisions['win']}|{decisions['loss']}|{decisions['open']}|{count}|")
    (OUT/'REPORT.md').write_text('\n'.join(lines) + '\n')
    print('\n'.join([*overview(rows), *scoreboard(rows, ('dev5', *CONTROLS, 'best')), *lines[-10:]]))


if __name__ == '__main__':
    main()
