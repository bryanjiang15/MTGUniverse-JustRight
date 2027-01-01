"""Check archived results. Exit nonzero for any observed unresolved failure."""
import argparse
import gzip
import json
from pathlib import Path

from probe import ROOT


def rows(path):
    with (gzip.open(path, 'rt') if path.suffix == '.gz' else path.open()) as stream:
        return [json.loads(x) for x in stream]


def failures(dest, engine):
    reference = None
    swap = dest / f'{engine}-swap.jsonl'
    web_swap = dest / f'{engine}-web-swap.jsonl'
    verified_override = False
    native_rows = rows(swap) if swap.exists() else []
    web_rows = rows(web_swap) if web_swap.exists() else []
    if native_rows and web_rows and isinstance(native_rows[-1], dict) and isinstance(web_rows[-1], dict):
        a, b = native_rows[-1], web_rows[-1]
        verified_override = (all(a[k] == b[k] for k in ('seed','mask','decision'))
                             and a['restored'] and a['simple'] != a['search']
                             and b['actions'] == [a['simple'],a['search'],a['simple']]
                             and b['same_evidence'] and b['replayed'])
        if not verified_override:
            yield 'supplemental override inconsistent'

    for platform in ('native', 'web'):
        runs = rows(dest / f'{engine}-{platform}.jsonl')
        if len(runs) != 3:
            yield f'{platform}: missing repeats'
        for i, run in enumerate(runs):
            label = f'{platform} {i}'
            if not run.get('games'):
                yield f'{label}: startup failed'
                continue
            games = run['games']
            if any(g.get('status') != 'complete' or not g.get('replay') for g in games):
                yield f'{label}: completion or replay'
            if games[0].get('trace') != games[-1].get('trace'):
                yield f'{label}: swap back'
            for g in games[1:3]:
                if not g.get('tested') or not g.get('replies'):
                    yield f'{label}: search coverage for seat mask {g.get("mask")}'
            if not verified_override and all(g.get('trace') == games[0].get('trace') for g in games[1:3]):
                yield f'{label}: no policy override on seed 1'
            fixtures = run['fixtures'].get('fixtures', '')
            if not fixtures or fixtures != run['fixture_repeat'].get('fixtures'):
                yield f'{label}: fixture replay'
            for line in fixtures.splitlines():
                if '=FAIL' in line:
                    yield f'{label}: {line[:160]}'
            actual = (fixtures, [(g.get('trace'), g.get('result')) for g in games])
            if reference is None:
                reference = actual
            elif actual != reference:
                yield f'{label}: different traces from native repeat 0'
            for m in run['micro']:
                hidden = m.get('hidden') or {}
                if not (m.get('unchanged') and m.get('advanced') and all(m['rejected'])
                        and all(m['applied']) and hidden.get('same_view_and_menu')
                        and hidden.get('same_search') and hidden.get('tested')):
                    yield f'{label}: branch, rejection or hidden test'
                    break
            if platform == 'web' and (run['cancel']['late'] or not run['cancel']['matches']):
                yield f'{label}: worker cancellation'
            for mask in ('0', '1'):
                for game in run[mask]:
                    if game['status'] != 'complete':
                        yield f'{label}: mask {mask} seed {game.get("seed")} {game["status"]}'
    for row in rows(dest / f'{engine}-arena.jsonl.gz'):
        if 'recovery' in row:
            if not all(row['recovery']['replay']):
                yield 'checkpoint replay changed'
        elif row['mismatch'] or row['completed'] != row['attempted']:
            yield f"arena repeat {row['rep']} pool {row['pool']} mask {row['mask']} " \
                  f"workers {row['workers']} mismatch {row['mismatch'][:10]} {row['status']}"


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('engine', choices=['sa', 'phase'])
    p.add_argument('--dest', type=Path, default=ROOT/'results')
    args = p.parse_args()
    issues = list(failures(args.dest, args.engine))
    for issue in issues:
        print(issue)
    print(len(issues), 'observed issues. Manual coverage review is still required.')
    raise SystemExit(bool(issues))
