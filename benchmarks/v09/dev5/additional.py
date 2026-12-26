"""Publish secondary experiments separately from primary comparisons."""
from collections import Counter, defaultdict
import statistics as st

from scores import (OUT, CONTROLS, LABELS, RIVALS, delta, identify, read, summarize_rows,
                    distribution_rows, replay_rows)

PEERS = ('dev4', 'tep', *CONTROLS)
BASE = '../../results/linux-x64-dev5/'


def fmt(value, scale=1, places=3):
    return '—' if value is None else f'{value/scale:,.{places}f}'


def times(rows, scale=1e6):
    yield '|Build|Case|N|' + '|'.join(LABELS[k] for k in PEERS) + '|Ratio to dev.4|Time vs best|RSS vs best|'
    yield '|---|---|---:|' + '---:|'*6 + '---|---|'
    for r in rows:
        times = [fmt(r['results'][k]['time'], scale) for k in PEERS]
        yield '|' + '|'.join(map(str, [*identify(r), *times, f"{delta(r,'dev4')[0]:.3f}×",
                                      r['scores']['best']['time'], r['scores']['best']['rss']])) + '|'


def outcomes(values):
    c = Counter(values)
    return ' / '.join(str(c[k]) for k in ('win', 'loss', 'open'))


def table_ratio(data, lang='dev4'):
    return st.median(data[lang]['ns'])/st.median(data['tep']['ns'])


def report():
    rows = list(summarize_rows(read('raw')))
    replay = list(replay_rows(rows))
    yield '# Application, memory and robustness studies'
    yield ''
    yield ('[Primary results](REPORT.md) · [Regressions](REGRESSIONS.md) · [Dashboard](index.html) · '
           f'[Application and cache CSV]({BASE}supplement.csv) · [Replay and sorting CSV]({BASE}replication.csv)')
    yield ''
    yield 'The studies below do not add to the 516 primary rows. Ratios above one favor dev.5.'
    yield ''
    yield '## Applications and startup'
    yield ''
    yield (f'[Raw CLI observations]({BASE}apps.json.gz). Process medians in ms with two warmups, 20 rounds '
           'and 20 separate RSS runs. N counts CSV rows, JSON records, word-corpus lines or expressions. '
           'The startup rows execute one process. Every run checks stdout and status.')
    yield ''
    apps = list(summarize_rows(read('apps')))
    yield from times(apps)
    yield ''
    yield '### Direct allocations on the large application fixtures'
    yield ''
    yield (f'[Diagnostics]({BASE}app-profile.json.gz) use the native IR and matching hosted object '
           'with separate, untimed allocation wrappers. Each invocation checks the output digest. '
           'The static probe table has 2²¹ slots to accommodate the old CSV table. The probe is '
           'excluded from all RSS figures. Only the tep versions are instrumented here. Library '
           'internals and external controls would require additional instrumentation.')
    yield ''
    yield '|App|N|Version|Requests|Cumulative B|Peak B|Live at return B|External copy B|Unknown frees|'
    yield '|---|---:|---|---:|---:|---:|---:|---:|---:|'
    profiles = read('app-profile')
    for r in profiles:
        if 'observations' not in r:
            continue
        obs = r['observations']
        assert len(obs) == 3
        values = [fmt(st.median(x[f] for x in obs), 1, 0)
                  for f in ('calls', 'bytes', 'peak_live', 'retained_live', 'copy_calls_bytes', 'unknown_frees')]
        yield '|'+'|'.join([r['name'], str(r['n']), LABELS[r['lang']], *values])+'|'
    yield ''
    yield 'Portable profiles use 60 additional invocations per application and version. The two busiest symbols include any inlined work.'
    yield ''
    for r in profiles:
        if 'histogram' in r:
            h = r['histogram']
            top = ', '.join(f'`{k}` ({n})' for k, n in list(h['counts'].items())[:2])
            yield f"- {LABELS[r['lang']]} {r['name']} recorded {h['samples']} samples, led by {top}."
    yield ''
    yield '## Repeated response cache'
    yield ''
    yield (f'[Raw results]({BASE}cache.json.gz). Medians in ms. Each call initializes 1,024 slots, '
           'publishes every replacement, reads survivors and drops all owned buffers. The skewed variant '
           'routes seven of eight updates to 64 hot slots. Timed batches and memory snapshots are independent.')
    yield ''
    yield from times(summarize_rows(read('cache')))
    yield ''
    yield '|Portable at 8,192 updates|Version|Peak B, first lifetime|Arena B, first|Arena B, 32nd|In use B, first|In use B, 32nd|Live B, 32nd|'
    yield '|---|---|---:|---:|---:|---:|---:|---:|'
    for r in read('cache')['rows']:
        if r['profile'] == 'portable' and r['n'] == 8192:
            for k in PEERS:
                snap = r['results'][k]['snapshots']
                values = [snap['1']['peak_live'], *(snap[j][field] for field in ('arena', 'retained_arena')
                                                    for j in ('1', '32')), snap['32']['retained_live']]
                yield '|'+'|'.join([r['name'], LABELS[k], *(f'{v:,}' for v in values)])+'|'
    yield ''
    yield '## Adaptive sort by distribution'
    yield ''
    yield (f'[Raw results]({BASE}collections.json.gz). Portable medians in µs. This independent study '
           'uses 20 seeds per shape. Both C programs inline the same adaptive implementation. Rust uses '
           'its standard unstable sort. Include generation, allocation, ordering, consumption and cleanup. '
           'No independent RSS pass was taken here.')
    yield ''
    yield from times(distribution_rows(), 1000)
    yield ''
    yield '## Held-out replay without performance counters'
    yield ''
    yield (f'[Raw replay]({BASE}replay.json.gz). Twenty rounds, relinked timer, same kernel objects '
           'and repetition counts, unseen input seeds. Each triplet shows wins / losses / unresolved. '
           'A repeated win requires separated intervals in both experiments. The columns do not isolate '
           'the effects of seed, layout, clock policy or shorter sampling individually.')
    yield ''
    yield '|Against|Primary|Replay|Repeated wins|Primary wins reversed|Replay geometric mean|'
    yield '|---|---|---|---:|---:|---:|'
    for k in RIVALS:
        a, b = ([r['scores'][k]['time'] for r in block] for block in (rows, replay))
        pairs = Counter(zip(a, b))
        mean = st.geometric_mean(delta(r, k)[0] for r in replay)
        yield f"|{LABELS[k]}|{outcomes(a)}|{outcomes(b)}|{pairs['win','win']}|{pairs['win','loss']}|{mean:.4f}×|"
    yield ''
    yield '## Placement controls'
    yield ''
    yield (f'[Matched links]({BASE}matched.json.gz) place the measured function sections in identical '
           'order and at matching addresses. The selected pre-relocation bytes, sizes and normalized '
           'names are compared independently. Each cell divides dev.4 time by dev.5 time over 30 '
           'fresh processes with 16 calls per batch, input seed 913. The [ordinary relinks](REGRESSIONS.md) '
           'vary inputs and shift the linked text without regrouping individual sections.')
    yield ''
    matched = read('matched')
    for name, item in matched['builds'].items():
        if name.endswith('/tep'):
            old = matched['builds'][name[:-3]+'dev4']
            assert [s[:3] for s in old['sections']] == [s[:3] for s in item['sections']]
            yield f"- {name.split('/')[0]} matched {len(item['sections'])} selected object sections before relocation."
    yield ''
    yield '|Build|Case|N|0|16|32|48|'
    yield '|---|---|---:|---:|---:|---:|---:|'
    for r in matched['rows']:
        yield '|'+'|'.join([*map(str, identify(r)), *(f'{v:.3f}×' for v in r['ratios'])])+'|'
    yield ''
    yield '## Core and allocator sensitivity'
    yield ''
    yield (f'[Raw samples]({BASE}sensitivity.json.gz) use varied inputs, portable links, 2N '
           'and 24 rounds. Ratios divide dev.4 time by dev.5 time. TCMalloc is preloaded for every '
           'implementation on CPU 4. CPU 10 is a different core type on the same machine.')
    yield ''
    yield '|Case|CPU 4|CPU 10|CPU 4 with TCMalloc|'
    yield '|---|---:|---:|---:|'
    blocks = defaultdict(dict)
    for r in read('sensitivity')['rows']:
        blocks[r['name']][r['cpu'], r['allocator']] = table_ratio(r['results'])
    for name, cases in blocks.items():
        yield '|' + name + '|' + '|'.join(f'{cases[key]:.3f}×' for key in
                                          [(4, 'glibc'), (10, 'glibc'), (4, 'tcmalloc')]) + '|'
    yield ''
    yield '## Compiler and editor cost'
    yield ''
    yield (f'[Phase runs]({BASE}latency.json.gz) show ms with 99% median intervals. '
           'The positional archive labels dev2 and dev3 mean dev.4 and dev.5 here.')
    yield ''
    yield '|Work|dev.4|dev.5|'
    yield '|---|---:|---:|'
    latency = read('latency')
    for k, samples in latency['rows'].items():
        values = []
        for lang in ('dev2', 'dev3'):
            sample = samples[lang]['stats']
            lo, hi = sample['ci99']
            values.append(f"{sample['median']/1e6:.4f} [{lo/1e6:.4f}, {hi/1e6:.4f}]")
        yield '|'+'|'.join([k, *values])+'|'
    yield ''
    yield (f'[Independent ownership check]({BASE}ownership.json.gz) uses two warmups and '
           '40 fresh processes per probe and size, with 99% intervals in µs.')
    yield ''
    yield '|Core|Records|dev.4|dev.5|'
    yield '|---|---:|---:|---:|'
    for r in read('ownership')['rows']:
        values = []
        for lang in ('dev4', 'tep'):
            summary = r['stats'][lang]
            lo, hi = summary['ci99']
            values.append(f"{summary['median']/1000:.2f} [{lo/1000:.2f}, {hi/1000:.2f}]")
        yield f"|{r['cpu']}|{r['width']}|"+'|'.join(values)+'|'


if __name__ == '__main__':
    (OUT/'SUPPLEMENT.md').write_text('\n'.join(report())+'\n')
