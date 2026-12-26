"""Publish application observations separately from the frozen 516-row family."""
from collections import defaultdict
import gzip
import json
import statistics as st

from scores import (CONTROLS, HERE, METRICS, OUT, RAW, RIVALS, decide, read, replay_rows,
                    scoreboard, stats, summarize_rows, validate, write_csv)

NAMES = dict(dev6='tep', tokio='rust')
LANGS = ('tep', 'dev5', *CONTROLS)


def interval(values):
    return stats(values)['ci99']


def median(values):
    return st.median(values)


def measures(times, rss, units, cpu=None, **extra):
    t = stats(times)
    r = dict(time=t['median'], rate=units*1e9/t['median'], rss=median(rss))
    if t['ci99']:
        r['time_ci'] = t['ci99']
    if min(rss) > 0:
        if interval(rss):
            r['rss_ci'] = interval(rss)
        per_mib = [units*1e9*1024/ns/kib for ns,kib in zip(times,rss,strict=True)]
        r['per_mib'] = median(per_mib)
        r['per_mib_ci'] = interval(per_mib)
    rates = [units*1e9/ns for ns in times]
    r['rate_ci'] = interval(rates)
    if cpu and min(cpu) > 0:
        r['cores'] = median(s*1e9/t for s,t in zip(cpu,times,strict=True))
        efficiency = [units/s for s in cpu]
        r.update(per_cpu=median(efficiency),per_cpu_ci=interval(efficiency))
    return r | extra


def value_decision(results, rivals, metric):
    bounds = [results.get(k,{}).get(metric+'_ci') for k in ('tep',*rivals)]
    if not all(bounds):
        return 'n/a'
    (lo,hi),*others = bounds
    if metric=='p99_us':
        if hi<min(r[0] for r in others):
            return 'win'
        if lo>min(r[1] for r in others):
            return 'loss'
    else:
        if lo>max(r[1] for r in others):
            return 'win'
        if hi<max(r[0] for r in others):
            return 'loss'
    return 'open'


def entry(group, name, n, results, note):
    assert set(results) == set(LANGS), (group, name, list(results))
    for sample in results.values():
        for key in list(sample):
            if key.endswith('_ci') and sample[key] is None:
                del sample[key]
    scores = {k:{m:decide(results, rivals, m) for m in METRICS} for k,rivals in RIVALS.items()}
    for k,rivals in RIVALS.items():
        for metric in ('rate','per_mib','per_cpu','p99_us'):
            scores[k][metric] = value_decision(results,rivals,metric)
        if group not in ('loopback','net-replay','budget','budget-replay') or 'fixed' in name:
            scores[k]['p99_us'] = 'n/a'
    if group=='scheduler' and name.startswith('idle'):
        for sample in results.values():
            for key in ('rate','rate_ci','per_mib','per_mib_ci'):
                sample.pop(key,None)
        for k in scores:
            for metric in ('time','rate','per_mib','per_cpu'):
                scores[k][metric]='n/a'
    if group=='scheduler' and name.startswith('direct-yield'):
        # C controls fuse the no-peer yield. Keep as a descriptive lower bound only.
        for k in ('best','clang','gcc'):
            scores[k] = {m:'n/a' for m in scores[k]}
        note += ', C no-peer lower bounds'
    return dict(group=group,name=name,n=n,profile='portable',results=results,scores=scores,note=note)


def workers():
    heap = {(r['group'],r['name'],r['n']):r['samples'] for r in read('app-heap')['rows']}
    assert len(heap)==24
    for group, seed in [('workers',611073),('heldout',482864)]:
        data = read(group)
        assert data['seed']==seed and data['trials']>=20
        for row in data['rows']:
            results = {}
            n = row['n']*row['lanes']
            for k,x in row['results'].items():
                assert len(x)==data['trials']
                wall,rss,user,system,voluntary,involuntary = zip(*x,strict=True)
                cpu = [(u+s)/1e6 for u,s in zip(user,system,strict=True)]
                results[k] = measures(wall,rss,n,cpu,voluntary=median(voluntary),
                                      involuntary=median(involuntary),
                                      stripped=data['builds'][k]['stripped_bytes'])
                probes = heap[group,row['name'],n][k]
                # GLib and yyjson own file buffers, tables and JSON documents in these
                # four C controls. Their internal allocations do not cross --wrap.
                if k in ('gcc','clang') and row['name'] in {
                        'parallel_json','parallel_csv','word_frequency','shared_kv'}:
                    continue
                if any(x['unknown_frees'] for x in probes):
                    continue
                for metric,key in [('heap','peak_live'),('traffic','bytes')]:
                    values = [x[key] for x in probes]
                    results[k][metric] = median(values)
                    results[k][metric+'_ci'] = [min(values),max(values)]
                for field,key in [('peak_live','peak_live'),('requested','bytes'),
                                  ('retained_live','retained_live'),('allocations','allocations')]:
                    results[k][field] = median(x[key] for x in probes)
            yield entry(group,row['name'],n,results,f"{row['lanes']} partition(s), full process")


def scheduler():
    for row in read('async')['rows']:
        results = {}
        for label,sample in row['results'].items():
            trials = sample['trials']
            time = [x['ns'] for x in trials]
            rss = [x['rss_kib'] for x in trials]
            v = measures(time,rss,row['n']*row['batches'],
                         cold=median(x['cold_ns'] for x in trials),
                         voluntary=median(x['voluntary'] for x in trials))
            heap = sample['heap']
            if not heap['unknown_frees']:
                v.update(allocations=heap['allocations'],peak_live=heap['peak_live'],
                         retained_live=heap['retained_live'],requested=heap['bytes'])
            for key,series in zip(('cycles','instructions','branch_misses','cache_misses'),
                                  zip(*(t['counters'] for t in trials if t.get('counters')))):
                v[key] = median(series)
            results[NAMES.get(label,label)] = v
        note = f"{row['batches']} batch(es), seed {row['seed']}, Rust uses Tokio"
        scope = f"{row['workers']} workers" if row['workers'] else 'current thread'
        yield entry('scheduler',f"{row['name']} · {scope}",row['n'],results,note)


def parallel():
    with gzip.open(HERE/'sync/raw.json.gz') as f:
        study = json.load(f)
    for row in study['rows']:
        results = {}
        for lang,series in row['samples'].items():
            k = NAMES.get(lang,lang)
            t = [trial[2]/row['reps'] for trial in series]
            assert abs(median(t)-row['time_ns'][lang])<1.01, (row['name'],median(t),row['time_ns'][lang])
            results[k] = measures(t,[x[7] for x in series],row['ops'],
                                  cold=median(x[1] for x in series) or None)
        yield entry('scaling', row['name']+f" · {row['workers']} workers",
                    row['n'], results, f"{row['unit']} per call, runtime control")


def api(group):
    data = read(group)
    groups = defaultdict(lambda:defaultdict(list))
    for row in data['rows']:
        assert row['completed']==row['offered']==len(row['latency_ns'])
        groups[row['lanes']][row['lang']].append(row)
    for lanes,clients in groups.items():
        results = {}
        for k,rows in clients.items():
            wall = [r['duration_ns'] for r in rows]
            rss = [r['server_peak_kib'] for r in rows]
            lat = sorted(ns/1e3 for r in rows for ns in r['latency_ns'])
            n = rows[0]['completed']
            quantiles = {f'p{q}_us':lat[(len(lat)*q+999)//1000-1] for q in (999,)}
            quantiles.update({f'p{q}_us':lat[(len(lat)*q+99)//100-1] for q in (50,95,99)})
            p99s = [sorted(r['latency_ns'])[(len(r['latency_ns'])*99+99)//100-1]/1e3 for r in rows]
            value = measures(wall,rss,n,[r['server_cpu_s'] for r in rows],**quantiles)
            value.update(completed=n,offered=n,failed=0,dropped=0,timed_out=0,
                         client_cores=median(r['client_cpu_ns']/r['duration_ns'] for r in rows),
                         p99_us_ci=interval(p99s))
            value['client_peak_fraction'] = max(r['client_cpu_ns']/r['duration_ns']/lanes for r in rows)
            # Use the Python generator only as a cross-check. It saturated some clients.
            if group=='taskapi' or value['client_peak_fraction']>.85:
                for key in ('time_ci','p99_us_ci','rate_ci','per_cpu_ci','per_mib_ci'):
                    value.pop(key,None)
            results[k] = value
        label = 'client' if lanes==1 else 'clients'
        detail = 'Python client, diagnostic only' if group=='taskapi' else 'native client'
        yield entry(group,f"SQLite · {lanes} {label}",n,results,detail+', closed loop, fresh connections')


def services():
    yield from api('taskapi-native')
    yield from api('taskapi')
    for filename in ('results','budget'):
        yield from loopback(filename)


def loopback(filename):
    net = json.loads((HERE/'net'/f'{filename}.json').read_bytes())
    groups = defaultdict(lambda:defaultdict(list))
    for row in net['rows']:
        key = row['phase'],row['workload'],row['mode'],row['rate'],row['offered']
        assert row['offered']==sum(row[x] for x in ('completed','failed','dropped','timed_out'))
        groups[key][row['lang']].append(row)
    for (phase,w,mode,rate,n),clients in sorted(groups.items()):
        results = {}
        for k,rows in clients.items():
            wall = [r['elapsed_s']*1e9 for r in rows]
            rss = [r['rss_kib'] for r in rows]
            cpu = [r['server_cpu_s'] for r in rows]
            client = [r['client_cpu_s']/r['elapsed_s'] for r in rows]
            ok = all(r['completed']==n and r['p99_us']<=net['p99_budget_us'] for r in rows)
            ok = ok and max(client)<=net['max_client_cpu_fraction']
            v = measures(wall,rss,n,cpu,client_cores=median(client))
            for field in ('failed','dropped','timed_out','completed','offered'):
                v[field] = sum(r[field] for r in rows)
            for field in ('p50_us','p95_us','p99_us','p999_us'):
                v[field] = median(r[field] for r in rows)
            v.update(p99_us_ci=interval([r['p99_us'] for r in rows]),
                     rate=median(r['rps'] for r in rows),qualified=int(ok))
            if not ok:
                for field in ('time_ci','p99_us_ci','rate_ci','per_cpu_ci','per_mib_ci','per_cpu','per_mib'):
                    v.pop(field,None)
            results[k]=v
        group = 'loopback' if phase=='primary' else 'net-replay'
        if filename=='budget':
            group = 'budget' if phase=='primary' else 'budget-replay'
        label = f"{w} · {mode}" + (f" {rate}/s" if rate else '')
        note = 'counts sum all trials, Rust uses Tokio'
        if mode!='fixed':
            # The injection schedule controls elapsed time. Compare tails and
            # efficiency at this offered rate, not small differences in the last reply.
            note += ', paced arrivals, compare p99 at equal load'
            for v in results.values():
                for field in ('time_ci','rate_ci'):
                    v.pop(field,None)
        yield entry(group,label,n,results,note)


def rank(row,field):
    # No winner when a rival has incomplete service, an overloaded generator
    # or unsupported intervals. Minimize p99, maximize the other metrics.
    samples = row['results']
    if not all(samples[k].get(field+'_ci') for k in LANGS):
        return 'n/a'
    for k in LANGS:
        low,high = samples[k][field+'_ci']
        others = [samples[j][field+'_ci'] for j in LANGS if j!=k]
        if field=='p99_us':
            if high<min(x[0] for x in others):
                return k
        elif low>max(x[1] for x in others):
            return k
    return 'open'


def worker_peaks(rows):
    census = read('app-recheck')
    assert census['builds'] == read('app-heap')['builds']
    extra = {(r['group'],r['name'],r['n']):r['samples'] for r in census['rows']}
    assert len(extra)==24
    yield '## Concurrent allocation ranges'
    yield ''
    yield ('Three initial invocations can miss scheduling variation. The first decision uses '
           'those ranges. The second uses 100 more invocations per revision with alternating '
           'order, the same checksum and identical executables. Live bytes include all '
           'concurrent shards. The final column is the difference in cumulative requested bytes '
           'per program, using the extended medians. A positive number means more in dev.6. '
           'The [full census](../../results/linux-x64-dev6/app-recheck.json.gz) retains both revisions.')
    yield ''
    yield '|Dataset|Work|N|Initial|dev.5 range B|dev.6 range B|Extended|Δ requested B|'
    yield '|---|---|---:|---|---:|---:|---|---:|'
    for row in rows:
        if row['group'] not in ('workers','heldout'):
            continue
        key = row['group'], row['name'], row['n']
        samples = extra[key]
        measurements = {}
        for k,series in samples.items():
            assert len(series)==100 and not any(s['unknown_frees'] for s in series)
            xs = [s['peak_live'] for s in series]
            measurements[k] = dict(heap_ci=[min(xs),max(xs)])
        intervals = ['–'.join(f'{n:,}' for n in measurements[k]['heap_ci']) for k in ('dev5','tep')]
        change = median(s['bytes'] for s in samples['tep'])-median(s['bytes'] for s in samples['dev5'])
        initial = row['scores']['dev5']['heap']
        decision = decide(measurements,['dev5'],'heap')
        yield '|'+'|'.join(map(str,[*key,initial,*intervals,decision,f'{change:+,.0f}']))+'|'


def scaling_board():
    with gzip.open(HERE/'sync/raw.json.gz') as f:
        study = json.load(f)
    data = [r for r in study['rows'] if r['unit']=='elements']
    yield '## Multicore scaling'
    yield ''
    yield ('Throughput divided by each implementation’s own one-worker throughput. '
           'Weak scaling keeps input per worker fixed. Ratios measure scaling only. '
           'They can favor a slow serial implementation. A winner must separate from every other '
           'ratio using conservative endpoint division. Bounds use the second and fourteenth '
           'of 15 observations for each of ten medians, giving at least 99% simultaneous '
           'coverage per comparison under the sign model. No suite-wide correction applies.')
    yield ''
    yield '|Work|N|Workers|dev.6|dev.5|GCC|Clang|Rust|Best scaling|'
    yield '|---|---:|---:|---:|---:|---:|---:|---:|---|'

    def bounds(r, lang):
        series = sorted(x[2]/r['reps'] for x in r['samples'][lang])
        assert len(series)==15
        return series[1], series[7], series[13]

    anchors = {(r['name'], r['n']):r for r in data if r['workers']==1}
    for r in sorted(data,key=lambda r:(r['name'],r['n'],r['workers'])):
        if r['workers']==1:
            continue
        factor = r['workers'] if r['name']=='weak' else 1
        anchor = anchors.get((r['name'],r['n']//factor))
        if not anchor:
            continue
        estimates = {}
        for lang in r['samples']:
            base, parallel = bounds(anchor,lang), bounds(r,lang)
            low, mid, high = (factor*b/p for b,p in zip(base,reversed(parallel),strict=True))
            estimates[NAMES.get(lang,lang)] = dict(scale_ci=(low,high),scale=mid)
        ratios = [f"{estimates[k]['scale']:.2f}×" for k in LANGS]
        yield '|'+'|'.join([r['name'],str(r['n']),str(r['workers']),*ratios,
                            rank(dict(results=estimates),'scale')])+'|'


def publish(rows):
    write_csv(rows, RAW/'supplement.csv')
    lines = ['# Worker applications and loopback services','',
             '[Dashboard](index.html) · [All metrics](../../results/linux-x64-dev6/supplement.csv) · '
             '[Reproduce](../../dev6/README.md) · [Async](../../../../docs/performance/ASYNC6.md) · '
             '[Parallel scaling](../../../../docs/performance/CONCURRENCY.md) · '
             '[Network trials](../../../../docs/performance/NETWORKING.md)','',
             'These experiments remain outside the historical 516 comparisons. '
             'Time decisions require separated 99% median intervals. '
             'Rates and ratios are descriptive, including on unresolved rows. '
             'On loopback, a single trial exceeding the p99 budget of 2 ms, dropping work or '
             'using more than 85% of the generator core makes that implementation ineligible. '
             'No five-way award is possible with an ineligible rival. '
             'Open-loop clocks are paced by the generator and receive no timing or rate rank. '
             'Each worker app time includes executable startup, I/O and cleanup. '
             'The SQLite API measures a request batch, with fresh service startup recorded separately. '
             'Taskapi-native uses a compiled generator. Python client trials are diagnostic only. '
             'The linked [application protocol](../../dev6/apps/README.md) defines units and fixture limits.','']
    for group in dict.fromkeys(row['group'] for row in rows):
        selected=[r for r in rows if r['group']==group]
        lines += [f'## {group} · {len(selected)} rows','',
                  'Times in µs per batch. The last two columns compare dev.6 with dev.5 and with '
                  'the fastest of GCC, Clang and Rust.','',
                  '|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|',
                  '|---|---:|---:|---:|---:|---:|---:|---|---|']
        for r in selected:
            times = [f"{r['results'][k]['time']/1000:.2f}" for k in LANGS]
            lines.append('|'+'|'.join([r['name'],str(r['n']),*times,r['scores']['dev5']['time'],
                                      r['scores']['best']['time']])+'|')
        size = None if group in ('workers','heldout') else 12
        lines += ['',*list(scoreboard(selected,('dev5',*CONTROLS,'best')))[:size],'']
    lines += ['## Throughput and resource efficiency','',
              'A winner must separate from all four peers. Throughput uses the stated work units '
              'per second. CPU efficiency divides units by server or process CPU seconds. '
              'Memory efficiency uses measured process RSS in MiB. SQLite charges the complete '
              'server CPU lifetime. Loopback uses the active window and its ending resident set. '
              'Latency decisions use the median per-trial p99 for matched fixed-rate loopback only. '
              'Closed-loop and saturation tests have no equal-throughput latency winner.','',
              '|Study|Work|N|dev.6 units/s|Rate winner|Lowest p99|Per CPU second|Per MiB|',
              '|---|---|---:|---:|---|---|---|---|']
    for r in rows:
        if r['group'] not in ('workers','heldout','taskapi-native','taskapi','loopback','net-replay','budget','budget-replay'):
            continue
        labels = [rank(r,k) for k in ('rate','p99_us','per_cpu','per_mib')]
        if r['group'] not in ('loopback','net-replay','budget','budget-replay') or 'fixed' in r['name']:
            labels[1]='n/a'
        lines.append('|'+'|'.join([r['group'],r['name'],str(r['n']),
                                  f"{r['results']['tep']['rate']:,.0f}",*labels])+'|')
    lines += ['',*scaling_board(),'',*worker_peaks(rows)]
    (OUT/'SUPPLEMENT.md').write_text('\n'.join(lines)+'\n')


def main():
    raw = read('raw')
    validate(raw)
    rows = list(summarize_rows(raw))
    extra = [*workers(), *services(), *scheduler(), *parallel()]
    publish(extra)
    template = (HERE/'dashboard.html').read_text()
    blob = json.dumps(rows+list(replay_rows(rows))+extra,separators=(',',':'),allow_nan=False)
    (OUT/'index.html').write_text(template.replace('/*ROWS*/',blob.replace('<',r'\u003c')))


if __name__=='__main__':
    main()
