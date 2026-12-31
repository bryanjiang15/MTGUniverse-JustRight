"""Locate the first override in a declared supplemental seed scan."""
import json
import sys
from probe import Native

worker = Native(sys.argv[1])
try:
    for seed in range(1, 51):
        rows = [worker.call('game', seed, m) for m in (0,1,2)]
        if any(r.get('status') != 'complete' for r in rows):
            print(json.dumps([seed, [r.get('status') for r in rows]]))
            continue
        for mask in (1,2):
            diff = next((i for i,(a,b) in enumerate(zip(rows[0]['trace'],rows[mask]['trace'])) if a != b), None)
            if diff is None:
                continue
            audit = worker.call('audit', seed, mask)
            back = worker.call('game', seed, 0)
            assert back['trace'] == rows[0]['trace'] and audit['replay']
            assert audit['trace'] == rows[mask]['trace']
            print(json.dumps(dict(seed=seed, mask=mask, decision=diff, simple=back['trace'][diff],
                search=audit['trace'][diff], evidence=audit['audit'][diff], restored=True)))
            sys.exit(0)
    sys.exit('no override through seed 50')
finally:
    worker.close()
