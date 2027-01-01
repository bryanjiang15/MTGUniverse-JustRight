"""Parse explicit two-player scenarios. Expectations never enter the engine request."""
import collections
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / 'fidelity'
MIN = dict(stack=20, costs=15, combat=25, triggers=20, replacement=20, layers=25,
           zones=20, copy=15, sba=15, hidden=10, loops=15)
FAILURES = """TEST_FIXTURE_ERROR REFERENCE_ORACLE_ERROR PROJECT_ADAPTER_ERROR
UNSUPPORTED_CARD UNSUPPORTED_MECHANIC ENGINE_RULES_BUG LEGAL_ACTION_ENUMERATION_BUG
HIDDEN_INFORMATION_LEAK REPLAY_DIVERGENCE STATE_MUTATION ENGINE_CRASH STALLED_DECISION
PERFORMANCE_TIMEOUT INCONCLUSIVE NOT_TESTED""".split()
BASIC = dict(zip('WUBRG', 'Plains Island Swamp Mountain Forest'.split()))


def parse(line):
    key, rules, position, steps, expected, illegal, note = line.strip().split('|')
    category = re.fullmatch(r'([a-z]+)\d{2,}', key)
    if not category or category[1] not in MIN or not all((rules, steps, expected, illegal, note)):
        raise ValueError(line)
    request = dict(op='run', id=key, seed=42, lifeA=20, lifeB=20, cards=[], steps=steps.split(';'))
    request['any_trigger_order'] = key in {
        'triggers02','triggers04','triggers07','triggers19','triggers20','zones06','copy05','copy08'}
    seen = set()
    for part in position.split(';'):
        zone, value = part.split('=', 1)
        if zone in seen or not value:
            raise ValueError(part)
        seen.add(zone)
        if zone in ('lifeA', 'lifeB'):
            request[zone] = int(value)
        elif zone in ('manaA', 'manaB'):
            request['cards'].extend([f'm{zone[-1].lower()}{i}', BASIC[c]] for i, c in enumerate(value, 1))
        elif re.fullmatch('[ab][lhge]?', zone):
            request['cards'].extend([zone + (str(i) if i > 1 else ''), name]
                                    for i, name in enumerate(value.split('+'), 1))
        else:
            raise ValueError(part)
    checks = {}
    for item in expected.split():
        field, value = item.split('=', 1)
        index, name = field.split('.', 1)
        if not name or not value or not 0 <= int(index) <= len(request['steps']) or field in checks:
            raise ValueError(item)
        checks[field] = value
    return dict(id=key, category=category[1], rules=rules, request=request,
                expected=checks, illegal=illegal, note=note)


def cases(strict=True):
    rows = {}
    scripts = set()
    for path in sorted(DATA.glob('*.psv')):
        for n, line in enumerate(path.read_text(encoding='utf8').splitlines(), 1):
            if not line.strip() or line.startswith('#'):
                continue
            try:
                row = parse(line)
                req = row['request']
                script = json.dumps([req[k] for k in ('cards', 'lifeA', 'lifeB', 'steps')])
                if row['id'] in rows or script in scripts:
                    raise ValueError('duplicate case or script')
                scripts.add(script)
                rows[row['id']] = row
            except Exception as e:
                raise ValueError(f'{path}:{n} {line}') from e
    if strict:
        counts = collections.Counter(r['category'] for r in rows.values())
        if collections.Counter(MIN) - counts:
            raise ValueError(counts)
    return rows


if __name__ == '__main__':
    print(collections.Counter(r['category'] for r in cases().values()))
