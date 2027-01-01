"""Recheck a supplemental native override independently in Chromium."""
import json
import sys
from probe import browser, ROOT

engine = sys.argv[1]
record = json.loads(((ROOT / (sys.argv[2] if len(sys.argv)>2 else 'results')) / f'{engine}-swap.jsonl').read_text().splitlines()[-1])
with browser(engine) as page:
    cold = page.evaluate('call(null)')
    assert 'cold_ms' in cold, cold
    runs = [page.evaluate('msg=>call(msg)', ['audit',record['seed'],m])
            for m in [0,record['mask'],0]]
    assert all(g['status'] == 'complete' and g['replay'] for g in runs)
    assert runs[0]['trace'] == runs[2]['trace']
    i = record['decision']
    assert runs[0]['trace'][i] == record['simple']
    assert runs[1]['trace'][i] == record['search']
    assert runs[1]['audit'][i] == record['evidence']
    print(json.dumps(dict(seed=record['seed'],mask=record['mask'],decision=i,
                          actions=[g['trace'][i] for g in runs],same_evidence=True,replayed=True)))
