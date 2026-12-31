"""Fixed manifest, ordered single-writer checkpoints, private audit logs."""
import argparse
import collections
import concurrent.futures as futures
import hashlib
import json
import sqlite3
import tempfile
import threading
import time
from pathlib import Path

import psutil

from probe import Native, ROOT

DECKS = [{}, {}]
for line in (ROOT / 'fixtures/decks.tsv').read_text().splitlines():
    seat, count, name = line.split('\t')
    DECKS[int(seat)][name] = int(count)


def validate(snapshot):
    deck, owned = snapshot['deck'], snapshot['owned']
    if deck != DECKS[snapshot['seat']] or sum(deck.values()) != 60:
        raise ValueError('unsupported deck')
    if any(owned.get(card, 0) < n for card, n in deck.items()):
        raise ValueError('unowned')


def connect(path):
    db = sqlite3.connect(path)
    db.execute('PRAGMA journal_mode=WAL')
    db.execute('PRAGMA synchronous=FULL')
    return db


def create(path, pool, mask):
    db = connect(path)
    db.executescript('''
        CREATE TABLE players (id INTEGER PRIMARY KEY, snapshot TEXT NOT NULL);
        CREATE TABLE matches (seed INTEGER PRIMARY KEY, a INT, b INT, versions TEXT,
            status TEXT, outcome TEXT, digest TEXT, trace TEXT);
        CREATE VIEW history AS SELECT seed, a AS id, outcome FROM matches
            UNION ALL SELECT seed, b, outcome FROM matches;
    ''')
    with db:
        for pid in range(pool):
            seat = pid % 2
            deck = DECKS[seat]
            snapshot = dict(seat=seat, owned=deck, deck=deck, collection=1, list=1,
                            policy=(mask >> seat) & 1, lesson=0)
            db.execute('INSERT INTO players VALUES(?,?)', (pid, json.dumps(snapshot)))
    db.execute('PRAGMA wal_checkpoint(TRUNCATE)')
    return db


def snapshot(db, pid):
    raw, = db.execute('SELECT snapshot FROM players WHERE id=?', (pid,)).fetchone()
    return json.loads(raw)


def manifest(db, seed, pool):
    a = 2 * ((seed - 1) % (pool // 2))
    ids = [a, a + 1]
    players = [snapshot(db, pid) for pid in ids]
    for i, p in enumerate(players):
        validate(p)
        assert p['seat'] == i
    versions = [[p[k] for k in ('list', 'collection', 'lesson', 'policy')] for p in players]
    return (seed, *ids, json.dumps(versions), players[0]['policy'] + 2 * players[1]['policy'])


def persist(db, assignment, row, durable):
    seed, a, b, versions, mask = assignment
    assert seed == row['seed'] and row.get('mask', mask) == mask
    trace = json.dumps(row.get('trace', []), separators=(',', ':'))
    digest = hashlib.sha256(trace.encode()).hexdigest()
    with db:
        db.execute('INSERT INTO matches VALUES(?,?,?,?,?,?,?,?)',
                   (seed, a, b, versions, row['status'], row.get('result', ''), digest,
                    trace if durable else None))
    return digest, len(trace.encode()) if durable else 0


def isolation(engine, path):
    db = create(path, 100, 1)
    worker = Native(engine)
    try:
        invalid = snapshot(db, 0)
        invalid['owned']['Mountain'] -= 1
        try:
            validate(invalid)
        except ValueError as err:
            assert str(err) == 'unowned'
        else:
            raise AssertionError('inventory not enforced')
        original = [snapshot(db, i) for i in range(100)]
        before = worker.call('game', 1, 1)
        persist(db, manifest(db, 1, 100), before, True)
        changed = snapshot(db, 0)
        changed['lesson'] += 1
        with db:
            db.execute('UPDATE players SET snapshot=? WHERE id=0', (json.dumps(changed),))
        # Interrupt with an uncommitted record and discard the worker process.
        db.execute('INSERT INTO matches(seed) VALUES(2)')
        db.close()
        worker.close()
        start = time.perf_counter()
        db = connect(path)
        seed = db.execute('SELECT MAX(seed)+1 FROM matches').fetchone()[0]
        assert seed == 2
        assert snapshot(db, 0) == changed
        assert all(snapshot(db, i) == original[i] for i in range(1, 100))
        restart_ms = (time.perf_counter() - start) * 1000
        for seed in range(seed, 5):
            row = worker.call('game', seed, 1)
            persist(db, manifest(db, seed, 100), row, True)
        assert db.execute('SELECT count(*),count(DISTINCT id) FROM history').fetchone() == (8, 8)
        assert db.execute('SELECT count(*) FROM history WHERE id=99').fetchone()[0] == 0
        try:
            persist(db, manifest(db, 1, 100), before, True)
        except sqlite3.IntegrityError:
            pass
        else:
            raise AssertionError('duplicate accepted')
        worker.close()
        identical = []
        for seed, expected, outcome in db.execute('SELECT seed,trace,outcome FROM matches ORDER BY seed'):
            replay = worker.call('game', seed, 1)
            identical.append(replay.get('trace') == json.loads(expected) and replay.get('result') == outcome)
        return dict(restart_ms=restart_ms, unique=4, history_rows=8, replay=identical,
                    duplicate_rejected=True, unowned_rejected=True, other_profiles_unchanged=True)
    finally:
        db.close()
        worker.close()


def usage(workers):
    procs = [psutil.Process()] + [psutil.Process(w.proc.pid) for w in workers if w.proc]
    cpu = rss = 0
    for proc in procs:
        try:
            rss += proc.memory_info().rss
            stat = proc.cpu_times()
            cpu += stat.user + stat.system
        except psutil.NoSuchProcess:
            pass
    return cpu, rss


def cell(engine, path, count, pool, workers, mask, durable, limit):
    db = create(path, pool, mask)
    initial = path.stat().st_size
    clients = [Native(engine) for _ in range(workers)]
    latencies = collections.Counter()
    statuses = collections.Counter()
    samples, raw = [], []
    size = decisions = tested = replies = fallback = 0
    stop = threading.Event()

    def monitor():
        while not stop.wait(.1):
            samples.append(usage(clients)[1])

    with futures.ThreadPoolExecutor(max_workers=workers) as executor:
        for worker in clients:
            worker.call('game', 1, mask)
        cpu0, rss0 = usage(clients)
        thread = threading.Thread(target=monitor)
        thread.start()
        start = time.perf_counter()
        try:
            for i in range(1, count + 1, workers):
                if time.perf_counter() - start > limit:
                    break
                batch = [manifest(db, seed, pool) for seed in range(i, min(i + workers, count + 1))]
                jobs = [executor.submit(w.call, 'game', m[0], m[-1]) for w, m in zip(clients, batch)]
                for m, job in zip(batch, jobs):
                    row = job.result()
                    digest, logged = persist(db, m, row, durable)
                    statuses[row['status']] += 1
                    size += logged
                    us = row.get('us', [])
                    latencies.update(us)
                    decisions += len(us)
                    tested += row.get('tested', 0)
                    replies += row.get('replies', 0)
                    fallback += row.get('fallback', 0)
                    raw.append([m[0], row['status'], row.get('result', '')[:100], digest,
                                len(us), row.get('ms'), logged])
            db.execute('PRAGMA wal_checkpoint(TRUNCATE)')
            elapsed = time.perf_counter() - start
            cpu, rss = usage(clients)
        finally:
            stop.set()
            thread.join()
            db.close()
            for worker in clients:
                worker.close()

    def percentile(p):
        seen = 0
        for us, freq in sorted(latencies.items()):
            seen += freq
            if seen >= decisions * p:
                return us

    return dict(pool=pool, workers=workers, mask=mask, durable=durable, goal=count,
                attempted=len(raw), completed=statuses['complete'], timeouts=statuses['timeout'],
                failures=len(raw)-statuses['complete']-statuses['timeout'], excluded=0,
                status=statuses, wall_s=elapsed, cpu_cores=(cpu-cpu0)/elapsed,
                games_hour=3600*statuses['complete']/elapsed, decisions=decisions,
                decisions_s=decisions/elapsed, p50_us=percentile(.5), p95_us=percentile(.95),
                rss_start=rss0, rss_peak=max([rss0,rss,*samples]), rss_end=rss,
                rss_samples=samples, registry_bytes=initial, db_growth=path.stat().st_size-initial,
                log_bytes=size, tested=tested, replies=replies, fallback=fallback, raw=raw)


def run(engine, dest, count, repeats, sustained, limit):
    dest.mkdir(exist_ok=True, parents=True)
    configs = [(2, 1, 0, False), (100, 1, 0, False), (1000, 1, 0, False),
               (100, 2, 0, False), (100, 1, 1, False), (100, 1, 1, True),
               (100, 2, 1, True)]
    if sustained:
        configs = [configs[-1]]
    suffix = 'sustained' if sustained else 'arena'
    with gzip_open(dest / f'{engine}-{suffix}.jsonl.gz') as out:
        for rep in range(repeats):
            with tempfile.TemporaryDirectory(dir=dest) as temp:
                checks = isolation(engine, Path(temp) / 'recovery.db')
                print(checks, flush=True)
                print(json.dumps(dict(rep=rep, recovery=checks)), file=out)
                reference = {}
                for i, config in enumerate(configs):
                    path = Path(temp) / f'{i}.db'
                    result = cell(engine, path, count, *config, limit)
                    mismatches = []
                    for seed, status, outcome, digest, *_ in result['raw']:
                        actual = (status, outcome, digest)
                        if actual != reference.setdefault((config[2], seed), actual):
                            mismatches.append(seed)
                    result.update(rep=rep, mismatch=mismatches)
                    print(json.dumps(result, separators=(',', ':')), file=out, flush=True)
                    print(config, result['status'], round(result['wall_s'], 3),
                          'mismatches', len(mismatches), flush=True)


def gzip_open(path):
    import gzip
    return gzip.open(path, 'wt', compresslevel=5)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('engine', choices=['phase', 'sa'])
    parser.add_argument('--dest', type=Path, default=ROOT / 'results')
    parser.add_argument('--count', type=int, default=1000)
    parser.add_argument('--repeats', type=int, default=3)
    parser.add_argument('--sustained', action='store_true')
    parser.add_argument('--limit', type=int, default=60)
    run(**vars(parser.parse_args()))
