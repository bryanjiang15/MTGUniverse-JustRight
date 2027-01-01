"""Build or verify the v1 pool from a checksum-pinned Oracle snapshot."""
import gzip
import hashlib
import json
from pathlib import Path
import re
import sys
from cases import cases, BASIC, DATA, ROOT

LOCK = DATA / 'pool.tsv'


def decks():
    lists = {}
    for line in (DATA / 'decks.txt').read_text(encoding='utf8').splitlines():
        archetype, *rows = line.split('|')
        cards = {}
        for row in rows:
            n, name = row.split(' ', 1)
            if name in cards or not 1 <= int(n) <= (60 if name in BASIC.values() else 4):
                raise ValueError(row)
            cards[name] = int(n)
        if sum(cards.values()) != 60 or archetype in lists:
            raise ValueError(archetype)
        lists[archetype] = cards
    if len(lists) < 12:
        raise ValueError('missing archetype')
    return lists


def atomic(card):
    if 'card_faces' in card:
        return None
    left, _, right = card['type_line'].partition(' — ')
    words = left.split()
    supers = {'Legendary', 'Basic', 'Snow', 'World', 'Ongoing'}
    return dict(name=card['name'], manaCost=card.get('mana_cost') or None,
                manaValue=card['cmc'], colors=card.get('colors', []),
                colorIdentity=card['color_identity'], power=card.get('power'),
                toughness=card.get('toughness'), loyalty=card.get('loyalty'),
                text=card.get('oracle_text',''), keywords=card.get('keywords',[]),
                layout=card['layout'], type=card['type_line'],
                supertypes=[w for w in words if w in supers],
                types=[w for w in words if w not in supers], subtypes=right.split(),
                identifiers={'scryfallOracleId':card['oracle_id']})


def script(name):
    front = name.split(' // ')[0]
    stem = re.sub('_+', '_', re.sub(r'[^\w -]', '', front.lower()).replace(' ', '_').replace('-', '_')).strip('_')
    path = ROOT / 'vendor/sa/cards/cardsfolder' / stem[0] / (stem + '.txt')
    return path.read_text(encoding='utf8') if path.is_file() else None


def selection(path, freeze=False):
    source = json.loads((DATA/'reference.json').read_text())['oracle']
    if hashlib.sha256(path.read_bytes()).hexdigest() != source['sha256']:
        raise ValueError('Oracle snapshot drift')
    required = {name for row in cases().values() for _,name in row['request']['cards']}
    required.update(name for deck in decks().values() for name in deck)
    required.update(line.split('\t')[2] for line in (ROOT/'fixtures/decks.tsv').read_text().splitlines())
    db = {}
    with gzip.open(path) as stream:
        for line in stream:
            c = json.loads(line)
            if (not c.get('oracle_id') or c.get('layout') in ('token','double_faced_token','emblem','art_series')
                or c.get('set_type') == 'memorabilia' or c.get('name','').startswith('A-')):
                continue
            if c['name'] in required or ('paper' in c['games'] and c['legalities']['legacy']=='legal'
                                         and c['layout']=='normal'):
                db[c['name']] = c
    if required - db.keys():
        raise ValueError(sorted(required - db.keys()))
    # Stable sample within printing eras. Never select based on engine support.
    pool = set(required)
    for low, high, size in [(1993,2005,150),(2005,2015,150),(2024,2028,200),(1993,2028,1000)]:
        names = sorted((n for n,c in db.items() if low <= int(c['released_at'][:4]) < high and n not in pool),
                       key=lambda n:db[n]['oracle_id'])
        pool.update(names[:min(size, 1000-len(pool))])
    if len(pool)!=1000 or len({db[n]['oracle_id'] for n in pool})!=1000:
        raise ValueError('pool is not 1000 distinct Oracle identities')
    rows = []
    manifest = ''
    for n in sorted(pool):
        c = db[n]
        manifest += '\t'.join((n,c['oracle_id'],c['id'],c['released_at']))+'\n'
        rows.append(dict(name=n,atomic=atomic(c),script=script(n)))
    if freeze:
        LOCK.write_text(manifest,encoding='utf8')
    if manifest != LOCK.read_text(encoding='utf8'):
        raise ValueError('pool drift')
    return rows


if __name__ == '__main__':
    records = selection(Path('out/oracle.gz'), '--freeze' in sys.argv)
    print(len(records), 'identities,', len(decks()), 'decks,', sum(bool(r['script']) for r in records), 'local script paths')
