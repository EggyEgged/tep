"""Keep adverse rows visible alongside the multiple-placement diagnostic."""
from publish import OUT, read, summarize_rows

rows = {(r['profile'], r['name'], r['n']): r for r in summarize_rows(read('raw'))}
layouts = read('layouts')
lines = [
    '# Placement sensitivity and regression ledger', '',
    '[Main ledger](REPORT.md) · [Relink trials](../../results/linux-x64-dev4/layouts.json.gz) · '
    '[Method](../../dev4/README.md) · [Interpretation](../../../../docs/performance/DEV4.md)', '',
    'Every timing loss is included along with the branch controls. Instruction and '
    'branch-miss changes are dev.4 minus dev.3 per invocation in the primary run. '
    'The last five columns divide dev.3 time by dev.4 in a separate varied-seed '
    'experiment. Below one favors dev.3. Pad sizes are in bytes.', '',
    '|Profile|Case|N|Primary|Δ instructions|Δ misses|0|64|144|256|512|',
    '|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|'
]
losses = set()
for sample in layouts['rows']:
    key = sample['profile'], sample['name'], sample['n']
    row = rows[key]
    decision = row['scores']['dev3']['time']
    if decision == 'loss':
        losses.add(key)
    a, b = (row['results'][l] for l in ('dev3', 'tep'))
    deltas = [f'{b[k]-a[k]:+.1f}' if k in a and k in b else '—' for k in ('instructions', 'branch_misses')]
    ratios = [f'{value:.3f}' for value in sample['ratios']]
    lines.append('|' + '|'.join([*map(str, key), decision, *deltas, *ratios]) + '|')
assert losses == {key for key, r in rows.items() if r['scores']['dev3']['time'] == 'loss'}
lines += ['', '## Memory increases', '',
          'Rows with higher peak RSS, live heap or cumulative requested bytes under the '
          'main decision rules. RSS is in KiB. Other sizes are in bytes.', '',
          '|Profile|Case|N|Measure|dev.3|dev.4|', '|---|---|---:|---|---:|---:|']
for key, row in rows.items():
    for metric in ('rss', 'heap', 'traffic'):
        if row['scores']['dev3'][metric] == 'loss':
            values = [row['results'][l][metric] for l in ('dev3', 'tep')]
            lines.append('|' + '|'.join(map(str, [*key, metric, *values])) + '|')
lines += ['', 'The two-worker reduction had the same 525,248–525,280 B range in both builds '
          'over [100 more runs each](../../results/linux-x64-dev4/peak-repeat.json.gz). '
          'Both medians were 525,280 B. The initial difference did not replicate.']
(OUT / 'REGRESSIONS.md').write_text('\n'.join(lines) + '\n')
