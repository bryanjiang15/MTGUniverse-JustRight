"""Aggregate raw repeats without removing short or failing runs."""
from statistics import median
from collections import defaultdict
from check import rows, ROOT
import sys
import math

base = ROOT / sys.argv[2] if len(sys.argv) > 2 else ROOT / 'results'
engine = sys.argv[1]

def spread(values):
    return f'{median(values):,.2f} ({min(values):,.2f}–{max(values):,.2f})'

def quantile(data, p):
    return sorted(data)[math.ceil(len(data) * p) - 1]

print('#', engine, 'measured repeats')
print('\nEach cell shows the median and range across runs. Times include contention where documented.\n')
for target in ['native','web']:
    path = base / f'{engine}-{target}.jsonl'
    if not path.exists(): continue
    runs = rows(path)
    print('##', target); print()
    if any('first' not in r for r in runs):
        print('Incomplete. See raw startup errors.\n')
        continue
    if target == 'web':
        print('Worker WASM init in ms', spread([r['cold']['cold_ms'] for r in runs]))
        print('\nMaximum observed linear memory in MiB',
              max(g['bytes'] for r in runs for g in r['games'] if 'bytes' in g) / 2**20)
    print('\nFirst micro request in ms', spread([r['first']['ms'] for r in runs]))
    print('\nCold game construction in ms',spread([r['first']['init_ns']/1e6 for r in runs]))
    print('\n| Warm operation | µs |\n|---|---:|')
    for field in ['init','clone','legal','apply']:
        print('|',field,'|',spread([m[field+'_ns']/1000 for r in runs for m in r['micro']]),'|')
    print('\n| Mask | Complete / attempted | Games/h | Decisions/s | p50 µs | p95 µs |\n|---|---:|---:|---:|---:|---:|')
    for mask in ['0','1']:
        values=[]
        for r in runs:
            games=r[mask]
            us=[v for g in games for v in g.get('us',[])]
            seconds=sum(g.get('ms',0) for g in games)/1000
            complete=sum(g['status']=='complete' for g in games)
            values.append((complete,3600*complete/seconds,len(us)/seconds,quantile(us,.5),quantile(us,.95)))
        print('|',mask,'|',sum(t[0] for t in values),'/',sum(len(r[mask]) for r in runs),'|',
              ' | '.join(spread(v) for v in list(zip(*values))[1:]),'|')
    print()
for suffix in ['arena','sustained']:
    path=base / f'{engine}-{suffix}.jsonl.gz'
    if not path.exists(): continue
    groups=defaultdict(list)
    recovery=[]
    for r in rows(path):
        if 'recovery' in r:
            recovery.append(r['recovery']['restart_ms'])
        else:
            groups[r['pool'],r['workers'],r['mask'],r['durable']].append(r)
    print('##',suffix); print()
    print('Checkpoint reopen and validation in ms',spread(recovery))
    print('\n| Profiles / workers / mask / logs | Complete / attempted | Fail / timeout / excluded / mismatch | Games/h | Decisions/s | p50 µs | p95 µs | CPU cores | Peak MiB | End − start MiB | DB B/game |\n|---|---|---|---|---|---|---|---|---|---|---|')
    for key,group in groups.items():
        print('|',' / '.join(map(str,key)),'|',sum(r['completed'] for r in group),'/',sum(r['attempted'] for r in group),
              '|',*(sum(r[f] for r in group) for f in ['failures','timeouts','excluded']),sum(len(r['mismatch']) for r in group),'|',
              ' | '.join(spread([r[k] for r in group]) for k in ['games_hour','decisions_s','p50_us','p95_us','cpu_cores']),
              '|',spread([r['rss_peak']/2**20 for r in group]),'|',spread([(r['rss_end']-r['rss_start'])/2**20 for r in group]),
              '|',spread([r['db_growth']/r['attempted'] for r in group]),'|')
    print()
