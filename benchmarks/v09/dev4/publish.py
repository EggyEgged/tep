"""Publish the five-way comparison from the archived samples, without a build."""
from collections import Counter
import csv
import gzip
import json
from pathlib import Path
import statistics as st
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'harness'))
from measure import stats

RAW = HERE.parent / 'results/linux-x64-dev4'
OUT = HERE.parent / 'reports/linux-x64-dev4'
LANGS = ('tep', 'dev3', 'gcc', 'clang', 'rust')
LABELS = ('dev.4', 'dev.3', 'GCC', 'Clang', 'Rust')
RIVALS = {l: [l] for l in LANGS[1:]} | {'best': list(LANGS[2:])}
METRICS = ('time', 'rss', 'heap', 'traffic', 'joint')
STATES = ('win', 'loss', 'tie', 'open', 'n/a')


def read(name):
    with gzip.open(RAW / (name + '.json.gz')) as f:
        return json.load(f)


def summarize(sample, build):
    t = stats(sample['ns'])
    rss = stats(sample.get('rss_kib', sample['peak_kib']))
    values = dict(time=t['median'], time_ci=t['ci99'], p95=t['p95'], p99=t['p99'],
                  calls_s=t['calls_s'], rss=rss['median'], rss_ci=rss['ci99'],
                  stripped=build['stripped_bytes'], build_ms=build.get('build_ns', 0) / 1e6 or None)
    if 'cold_ns' in sample:
        values.update(cold=st.median(sample['cold_ns']), allocations=sample['allocations'],
                      requested=sample['allocated_bytes'])
    if sample.get('counters'):
        for key, series in zip(('cycles', 'instructions', 'branch_misses', 'cache_misses'),
                               zip(*sample['counters']), strict=True):
            values[key] = st.median(series)
    if 'snapshots' in sample:
        first = sample['snapshots']['1']
        values.update(first)
        values['arena_32'] = sample['snapshots']['32']['arena']
        values['retained_32'] = sample['snapshots']['32']['retained_arena']
    if 'heap' in sample:
        for key in sample['heap'][0]:
            values[key] = st.median(h[key] for h in sample['heap'])
        # C library allocations behind calls such as getline may escape --wrap.
        if not any(h['unknown_frees'] for h in sample['heap']):
            for metric, field in [('heap', 'peak_live'), ('traffic', 'bytes')]:
                xs = [h[field] for h in sample['heap']]
                values[metric] = st.median(xs)
                values[metric + '_ci'] = [min(xs), max(xs)]
    if values.get('sampled_stack') == 0:
        values['sampled_stack'] = None
    return values


def decide(results, rivals, metric):
    if metric == 'joint':
        outcomes = [decide(results, rivals, key) for key in ('time', 'rss', 'heap')]
        if 'n/a' in outcomes:
            return 'n/a'
        if 'loss' in outcomes:
            return 'loss'
        if all(x == 'win' for x in outcomes):
            return 'win'
        return 'tie' if all(x == 'tie' for x in outcomes) else 'open'
    key = metric + '_ci'
    if any(not results.get(l, {}).get(key) for l in ['tep', *rivals]):
        return 'n/a'
    low, high = results['tep'][key]
    first, last = [min(results[l][key][i] for l in rivals) for i in (0, 1)]
    if high < first:
        return 'win'
    if low > last:
        return 'loss'
    if metric in ('heap', 'traffic') and low == high == first == last:
        return 'tie'
    return 'open'


def summarize_rows(data):
    for row in data['rows']:
        profile, group = row['profile'], row['group']
        builds = data.get('builds', {})
        results = {lang: summarize(s, builds.get(f'{profile}/{group}/{lang}', s))
                   for lang, s in row['results'].items()}
        scores = {key: {metric: decide(results, rivals, metric) for metric in METRICS}
                  for key, rivals in RIVALS.items()}
        yield dict(name=row['name'], n=row['n'], profile=profile, group=group,
                   results=results, scores=scores)


def write_csv(rows, path):
    records = []
    for row in rows:
        for lang, result in row['results'].items():
            rec = {key: row[key] for key in ('group', 'name', 'profile', 'n')}
            rec['lang'] = lang
            for k, v in result.items():
                if k.endswith('_ci'):
                    rec[k + '_low'], rec[k + '_high'] = v
                else:
                    rec[k] = v
            for rival, scores in row['scores'].items():
                for k, score in scores.items():
                    rec[f'{k}_vs_{rival}'] = score
            records.append(rec)
    with path.open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for r in records for k in r)))
        writer.writeheader()
        writer.writerows(records)


def scoreboard(rows):
    lines = ['|Metric|Against|Wins|Losses|Ties|Open|Unavailable|', '|---|---|---:|---:|---:|---:|---:|']
    for metric in METRICS:
        for key in RIVALS:
            counts = Counter(r['scores'][key][metric] for r in rows)
            lines.append(f'|{metric}|{key}|' + ''.join(f'{counts[s]}|' for s in STATES))
    return lines


def validate(data):
    expected = {(profile, c[0], c[2] * scale) for module in ('compute', 'systems', 'library')
                for c in __import__(module).CASES for scale in (1, 2, 4)
                for profile in ('portable', 'native')}
    assert len(data['rows']) == len(expected) == 516
    for row in data['rows']:
        expected.remove((row['profile'], row['name'], row['n']))
        assert list(row['results']) == list(LANGS)
        for s in row['results'].values():
            assert len(s['ns']) == data['metadata']['args']['trials'] >= 20
            assert len(s['rss_kib']) == 20 and len(s['heap']) == 3
        for name in ('order', 'rss_order'):
            order = row[name]
            assert all(sorted(order[i:i+5]) == list('01234') for i in range(0, len(order), 5))


def main():
    data = read('raw')
    validate(data)
    rows = list(summarize_rows(data))
    OUT.mkdir(parents=True, exist_ok=True)
    write_csv(rows, RAW / 'measurements.csv')
    lines = ['# Runtime and memory ledger · dev.4', '',
             '[Interactive comparison](index.html) · [Regressions](REGRESSIONS.md) · [CSV](../../results/linux-x64-dev4/measurements.csv) · '
             '[Raw trials](../../results/linux-x64-dev4/raw.json.gz) · [Protocol](../../dev4/README.md)', '',
             'Time and RSS use simultaneous within-row median bounds. Heap is peak live requested bytes '
             'and traffic is cumulative requested bytes across wrapped calls. The heap columns use '
             'three-run ranges. Joint wins require strictly lower time, RSS and live heap. A joint '
             'loss indicates at least one demonstrated disadvantage. Missing observations take precedence. '
             'Best uses the minimum endpoint across the three non-tep implementations for each metric.', '']
    for profile in ('both', 'portable', 'native'):
        selected = [r for r in rows if r['profile'] == profile or profile == 'both']
        lines += [f'## {profile.title()} · {len(selected)} rows', '', *scoreboard(selected), '']
    lines += ['## Per-row comparisons', '',
              'Times in µs. Each decision group gives time, RSS, live heap and joint results in order.', '',
              '|Profile|Kernel|N|' + '|'.join(LABELS) + '|vs dev.3|vs best|',
              '|---|---|---:|---:|---:|---:|---:|---:|---|---|']
    for r in rows:
        times = '|'.join(f"{r['results'][l]['time']/1000:.3f}" for l in LANGS)
        decisions = [' / '.join(r['scores'][k][m] for m in ('time', 'rss', 'heap', 'joint'))
                     for k in ('dev3', 'best')]
        lines.append(f"|{r['profile']}|{r['name']}|{r['n']}|{times}|{'|'.join(decisions)}|")
    (OUT / 'REPORT.md').write_text('\n'.join(lines) + '\n')
    extra = []
    for name in ('cache', 'apps'):
        if (RAW / (name + '.json.gz')).exists():
            dataset = read(name)
            for row in dataset['rows']:
                assert all(len(s['rss_kib']) == 20 for s in row['results'].values())
            extra.extend(summarize_rows(dataset))
    if extra:
        write_csv(extra, RAW / 'supplement.csv')
    template = (HERE / 'dashboard.html').read_text()
    (OUT / 'index.html').write_text(template.replace('/*ROWS*/', json.dumps(rows + extra, separators=(',', ':'))))
    print('\n'.join(scoreboard(rows)))


if __name__ == '__main__':
    main()
