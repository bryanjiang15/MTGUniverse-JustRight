"""Audit an unfocused Full artifact. Preserve failed trials in every denominator."""
import gzip
import json
import math
import sys
from collections import Counter
from pathlib import Path

from cases import cases
from pool import decks
from extended import same_trace, workload


def records(path):
    with gzip.open(path) as stream:
        yield from map(json.loads, stream)


def review(folder, engine):
    def path(suffix):
        return folder / (engine + suffix)

    results = json.loads((folder / 'comparison.json').read_text())[engine]
    rows = cases()
    native = dict(records(path('.jsonl.gz')))
    if results.keys() != rows.keys() or native.keys() != rows.keys():
        raise ValueError('Incomplete native matrix')
    for key, row in rows.items():
        states = native[key].get('states', [])
        matches = not native[key].get('error')
        for field, expected_value in row['expected'].items():
            step, name = field.split('.', 1)
            if int(step) >= len(states) or name not in states[int(step)]:
                matches = False
                break
            value = states[int(step)][name]
            actual = value if isinstance(value, str) else json.dumps(value, separators=(',', ':'))
            matches &= actual == expected_value
        if matches != (results[key]['status'] == 'MATCH'):
            raise ValueError(f'Inconsistent predicate result for {key}')
    for key in ('combat20', 'hidden03', 'hidden05', 'hidden06', 'hidden07'):
        if results[key]['status'] != 'MATCH':
            raise ValueError(f'{engine} regression in {key}')
    if engine == 'sa':
        sizes = sorted(len(action['blocks']) for step in native['combat20']['trace']
                       for action in step['menu'] if action.get('kind') == 'declareBlockers')
        if sizes != [0, 2]:
            raise ValueError(f'Invalid menace menu {sizes}')
    print(engine, Counter(r['status'] for r in results.values()))
    trace = [t for r in native.values() for t in r.get('trace', [])]
    print('offers', sum(t['offers'] for t in trace), 'rejections',
          sum(len(t['rejected']) for t in trace), 'mutations',
          sum(t['mutated'] for t in trace), 'replay failures',
          sum(t['replay'] is False for t in trace))
    controls = list(records(path('-controls.jsonl.gz')))
    cells = {(key, g['seed']) for key, g in controls}
    expected = {(f'control-{i:03b}', seed) for i in range(8) for seed in (7,31,73)}
    if cells != expected or len(controls) != 24:
        raise ValueError('Missing or repeated control')
    print('controls', Counter((g['status'], g.get('replay')) for _,g in controls))
    random = list(records(path('-random.jsonl.gz')))
    if sorted(r['request']['seed'] for _,r,_ in random) != list(range(48)):
        raise ValueError('Missing or repeated random seed')
    print('seeded', Counter(ok for ok,_,_ in random))
    lists = decks()
    identities = set().union(*lists.values())
    present = {name for row in rows.values() for _, name in row['request']['cards']}
    touched = set()
    for key, row in rows.items():
        if results[key]['status'] != 'MATCH':
            continue
        slots = dict(row['request']['cards'])
        for step in row['request']['steps']:
            words = step.split()
            if words[0] in ('cast', 'play', 'activate') and words[1] in slots:
                touched.add(slots[words[1]])
    print('expanded identities', len(identities), 'present', len(identities & present),
          'scripted in matches', len(identities & touched))
    for label, deck in lists.items():
        print(label, 'absent from all setups', len(deck.keys() - present), 'of', len(deck))
    browser = list(records(path('-browser.jsonl.gz')))
    parity = {k:same_trace(native[k], r) for k,r in browser if k in native}
    if parity.keys() != rows.keys() or parity != json.loads(path('-parity.json').read_text()):
        raise ValueError('Missing or inconsistent browser evidence')
    print('parity', Counter(parity.values()))
    for k, status in parity.items():
        if status != 'MATCH':
            print(k, status)
    for target, samples in [('native', list(records(path('-complex.jsonl.gz')))),
                            ('browser', [r for r in browser if r[0] not in native])]:
        for key,_ in workload():
            trials = [r[-1] for r in samples if r[0] == key]
            times = sorted(s['decision'] for r in trials if not r.get('error')
                           for s in (r.get('measure') or {}).get('ns', []))
            p95 = times[math.ceil(.95*36)-1]/1e6 if len(times)==36 and len(trials)==3 else None
            print(target, key, len(times), 'of 36 decision p95 ms', p95)


if __name__ == '__main__':
    for name in ('phase','sa'):
        review(Path(sys.argv[1]), name)
