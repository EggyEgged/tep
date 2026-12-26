"""Generate the adverse-result ledger and the cross-revision opportunity inventory."""
from collections import Counter
import csv
import statistics as st

from scores import OUT, RAW, CONTROLS, delta, identify, read, replay_rows, summarize_rows


# These are interventions to investigate, not a causal attribution from wall time.
FAMILIES = {
    'Scalar': ('integer_mix float_recurrence midpoint_integral polynomial mandelbrot harmonic_oscillator',
               'Separate dependent chains from independent lanes. Hoist checks only with a range proof. Keep strict FP operation order.'),
    'Dense': ('vector_add dot_product integer_reduction matrix_multiply matrix_transposed simd_u32x4',
              'Prove non-aliasing across owned slices. Tile large strides and count vector lanes in the optimized loop.'),
    'Search': ('binary_search linear_search linear_search_miss substring_scan levenshtein stable_filter',
               'Test bulk predicates or packed frontiers. Keep first-match order, Unicode boundaries and stable compaction.'),
    'Graph': ('breadth_first shortest_path_dag tree_depth_first pointer_chase random_read sequential_read',
              'Compare packed adjacency and offsets. Separate data construction, pointer dependencies and locality.'),
    'Storage': ('allocate_32b allocate_256kib byte_reallocation arena_slots memory_copy memory_fill stack_histogram heap_churn box_drop',
                'Measure allocator and page faults separately from touching payload. Try owner reuse where no address escapes.'),
    'Vectors': ('vec_growth vec_borrowed vec_owned iterator_fused iterator_stored',
                'Track required capacities, element moves and snapshots. Fuse only if callbacks and drops retain their order.'),
    'Tables': ('hashmap_lookup hashmap_remove hashset',
               'Separate slot state from payload. Compare grouped metadata with the bulk fill and audit collision repair and failed growth.'),
    'Ordered': ('treemap treeset deque binary_heap',
                'Test packed nodes, ring index increments and hole-based sifts with panic-safe repair. Charge materialization.'),
    'Ordering': ('heapsort sort_dedup parallel_sort_2',
                 'Keep the explicit heapsort contract. Compare branch, partition and worker-start costs on unseen distributions.'),
    'Calls': ('direct_call indirect_call generic_trait dynamic_trait closure enum_match option_result',
              'Use exact receiver provenance before devirtualization. Compare machine-code layout and check for missed scalar replacement.'),
    'Text': ('string_build string_find string_split string_replace utf8_validate',
             'Separate construction from scanning. Compare longer delimiter runs and dense matches with checked output sizing.'),
    'Conversion': ('integer_parse float_parse format_interpolate',
                   'Check digit accumulation, rounding fallback and temporary ownership. Specialize only on proven exact ranges.'),
    'Codecs': ('json_roundtrip csv_roundtrip http_parse buffered_lines',
               'Measure boundary scans and output traffic. Extend borrowed or direct decoding without changing error precedence.'),
    'Scheduling': ('thread_spawn_join mutex rwlock atomic_two_threads bounded_channel thread_pool parallel_sum_1 parallel_sum_2 parallel_sum_4 mutex_two_threads',
                   'Split creation, blocking, notification and useful work. Compare pooling only where worker identity is unobservable.'),
    'Async': ('async_spawn_yield cancel_child future_poll',
              'Trace wakes, enqueue transitions and captured state. Check nested cancellation and fairness before coalescing.'),
    'Services': ('file_roundtrip directory_roundtrip tcp_echo udp_echo sqlite_insert_sum process_status',
                 'Separate library, kernel and external work. Test buffered calls only when framing, durability and exit behavior agree.'),
}
FAMILY = {name: group for group, (items, _) in FAMILIES.items() for name in items.split()}


def counts(rows, key):
    c = Counter(r[key] for r in rows)
    return '/'.join(str(c[x]) for x in ('win', 'loss', 'tie', 'open', 'n/a'))


def inventory(rows):
    with (RAW.parent/'linux-x64-dev5/measurements.csv').open() as f:
        old = {(r['profile'], r['name'], int(r['n'])): r for r in csv.DictReader(f) if r['lang'] == 'tep'}
    assert set(old) == set(rows)
    assert {k[1] for k in rows} == set(FAMILY) and len(FAMILY) == 86
    yield '## Competitive gaps by kernel'
    yield ''
    yield ('Each entry accounts for all six measurements of one kernel. Counts are wins / losses / '
           'ties / unresolved / unavailable against the best C or Rust result per metric. The old column '
           'uses the published dev.5 decisions. The new columns use the dev.6 run. The ratio is the '
           'geometric mean of the fastest control time divided by dev.6 time. The last columns show '
           'the largest separated time deficit in µs and live-byte excess in B, independently. '
           'A dash means no established loss. The [differences file](../../results/linux-x64-dev6/gaps.csv) '
           'resolves every profile, size and rival with counter differences where available.')
    yield ''
    yield '|Family|Kernel|Old time|Time|Heap|RSS|Speed ratio|Worst µs|Worst B|'
    yield '|---|---|---|---|---|---|---:|---:|---:|'
    for name, group in FAMILY.items():
        keys = [k for k in rows if k[1] == name]
        assert len(keys) == 6
        selected = [rows[k] for k in keys]
        current = [r['scores']['best'] for r in selected]
        times = [delta(r, 'best') for r in selected]
        ratio = st.geometric_mean(t[0] for t in times)
        losses = []
        for metric in ('time', 'heap'):
            diffs = [delta(r, 'best', metric)[1] for r in selected if r['scores']['best'][metric] == 'loss']
            fmt = (lambda v: f'{v/1000:.3f}') if metric == 'time' else (lambda v: f'{v:g}')
            losses.append(fmt(max(diffs)) if diffs else '—')
        yield '|' + '|'.join([group, name, counts([old[k] for k in keys], 'time_vs_best'),
                              *(counts(current, m) for m in ('time', 'heap', 'rss')),
                              f'{ratio:.3f}×', *losses]) + '|'
    yield ''
    yield '### Experiments suggested by each family'
    yield ''
    yield 'These are hypotheses. Retired instructions can isolate changes in work, but cannot assign a wall-time difference to one cause.'
    yield ''
    for group, (_, question) in FAMILIES.items():
        yield f'- **{group}.** {question}'


def replication(rows):
    """Keep every adverse replay in view even when the primary row was open."""
    second = {identify(r):r for r in replay_rows(list(rows.values()))}
    assert set(second)==set(rows)
    yield '## Independent replay of adverse results'
    yield ''
    yield ('This table includes each dev.5 timing loss from either run. The original objects '
           'were relinked without counter setup. Seeds and trial order changed. A repeated '
           'loss requires separated intervals in both runs. The primary score stays fixed.')
    yield ''
    yield '|Build|Work|N|Primary|Replay|Primary change µs|Replay change µs|'
    yield '|---|---|---:|---|---|---:|---:|'
    losses = 0
    for key,row in rows.items():
        other = second[key]
        labels = [r['scores']['dev5']['time'] for r in (row,other)]
        if 'loss' in labels:
            losses += 1
            diffs = [f"{delta(r,'dev5')[1]/1000:+.3f}" for r in (row,other)]
            yield '|'+'|'.join(map(str,[*key,*labels,*diffs]))+'|'
    if not losses:
        yield ''
        yield 'Neither series had a separated timing loss against dev.5.'
    yield ''
    yield '## Largest repeatable time gaps'
    yield ''
    yield ('Worst absolute deficit for each kernel with a separated loss to the best control '
           'in both timing series. The control shown is fastest on the primary row. '
           'Instructions and voluntary switches are the candidate minus that control. '
           'Instructions are per invocation on the caller. Switch counts include the full '
           'process and can depend on the calibrated repetition count.')
    yield ''
    yield '|Work|Build|N|Fastest|Time deficit µs|Replay deficit µs|Δ instructions|Δ voluntary switches|'
    yield '|---|---|---:|---|---:|---:|---:|---:|'
    worst = {}
    for key,r in rows.items():
        if any(x['scores']['best']['time']!='loss' for x in (r,second[key])):
            continue
        loss = delta(r,'best')[1]
        if r['name'] not in worst or worst[r['name']][0]<loss:
            worst[r['name']] = (loss,key)
    for loss,key in sorted(worst.values(),reverse=True):
        profile,name,n = key
        values = rows[key]['results']
        best = min(CONTROLS,key=lambda k:values[k]['time'])
        gaps = []
        for m in ('instructions','voluntary'):
            x,y = values['tep'].get(m),values[best].get(m)
            gaps.append('—' if x is None or y is None else f'{x-y:+.1f}')
        yield '|'+'|'.join(map(str,[name,profile,n,best,f'{loss/1000:.3f}',
                                    f"{delta(second[key],'best')[1]/1000:.3f}",*gaps]))+'|'


def main():
    rows = {identify(r): r for r in summarize_rows(read('raw'))}
    layouts = read('layouts')
    diagnostic = read('diagnostics')
    lines = ['# Adverse results and competitive gaps', '',
             '[Full ledger](REPORT.md) · [Relinks](../../results/linux-x64-dev6/layouts.json.gz) · '
             '[Profiles and repeated peaks](../../results/linux-x64-dev6/diagnostics.json.gz) · '
             '[Discarded experiments](../../../../docs/performance/DEV6.md#regression-and-experiment-ledger) · '
             '[Interpretation](../../../../docs/performance/DEV6.md)', '',
             '## Other studies', '',
             'The first complete [candidate](../../results/linux-x64-dev6/before-callbacks) lost on '
             'four two-worker reductions. The [diagnosis and correction](../../../../docs/performance/DEV6.md#from-a-regression-to-a-direct-parallel-callback) '
             'include the change in active lanes. The final historical tables below keep the original denominator.', '',
             'For worker programs see the [initial and extended ranges](SUPPLEMENT.md#concurrent-allocation-ranges) '
             'including cumulative bytes. Separate ledgers cover [parallel scaling and channels](SYNC.md), '
             '[task fairness and scheduler cost](ASYNC.md), [network overload](../../dev6/net/REPORT.md), '
             '[latency misses](../../dev6/net/BUDGET.md) and [post-close retention](../../../../docs/performance/MEMORY.md#connections-pages-and-retained-storage).', '',
             '## Time versus dev.5', '',
             'Every separated time loss is included, along with prior regressions and selected systems '
             'controls. Deltas are dev.6 minus dev.5 for the primary run. The five padded links reuse '
             'the same kernel objects and a different sequence of inputs. Ratios below one favor dev.5. '
             'Some cases ignore their seed. None of these auxiliary runs changes the primary decisions.', '',
             '|Profile|Case|N|Primary|Δ µs|Δ instructions|Δ branch misses|0 B|64 B|144 B|256 B|512 B|',
             '|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|']
    losses = set()
    for sample in layouts['rows']:
        key = identify(sample)
        row = rows[key]
        decision = row['scores']['dev5']['time']
        if decision == 'loss':
            losses.add(key)
        before, after = (row['results'][l] for l in ('dev5', 'tep'))
        diffs = [f'{after[k]-before[k]:+.1f}' if k in before and k in after else '—'
                 for k in ('instructions', 'branch_misses')]
        ratios = [f'{value:.3f}' for value in sample['ratios']]
        lines.append('|' + '|'.join([*map(str, key), decision, f"{(after['time']-before['time'])/1000:+.3f}",
                                    *diffs, *ratios]) + '|')
    assert losses == {k for k, r in rows.items() if r['scores']['dev5']['time'] == 'loss'}
    lines += ['', '## Memory increases versus dev.5', '',
              'All separated increases are included. Peak RSS uses KiB. Peak live heap and cumulative '
              'requests use bytes. The last column shows the minimum and maximum peak in 100 additional '
              'invocations per version for each live-heap loss, with dev.5 first.', '',
              '|Profile|Case|N|Measure|dev.5|dev.6|Δ|Repeat ranges|',
              '|---|---|---:|---|---:|---:|---:|---|']
    repeats = {identify(r): r['samples'] for r in diagnostic['peaks']}
    for key, row in rows.items():
        for metric in ('rss', 'heap', 'traffic'):
            if row['scores']['dev5'][metric] != 'loss':
                continue
            before, after = [row['results'][l][metric] for l in ('dev5', 'tep')]
            extra = []
            if metric == 'heap':
                for lang in ('dev5', 'tep'):
                    xs = [s['peak_live'] for s in repeats[key][lang]]
                    assert len(xs) == 100
                    extra.append(f'{min(xs)}–{max(xs)}')
            lines.append('|' + '|'.join(map(str, [*key, metric, before, after, after - before,
                                                 ' / '.join(extra) or '—'])) + '|')
    if not any(r['scores']['dev5'][metric] == 'loss' for r in rows.values()
               for metric in ('rss', 'heap', 'traffic')):
        lines += ['', 'No comparison showed a separated increase in any of the three measures. '
                  'Variable and overlapping observations remain unresolved.']
    lines += ['', *replication(rows), '', *inventory(rows)]
    (OUT/'REGRESSIONS.md').write_text('\n'.join(lines) + '\n')


if __name__ == '__main__':
    main()
