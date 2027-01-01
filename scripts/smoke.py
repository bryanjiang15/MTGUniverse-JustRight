"""Validate a real match, replay and all scripted cases on a fresh native worker."""
import json
import sys
from probe import Native

worker = Native(sys.argv[1])
try:
    game = worker.call('audit', 1, 1)
    fixtures = worker.call('fixtures', 1, 0)
    print(json.dumps({k:v for k,v in game.items() if k not in ('audit','us','trace')}))
    print(fixtures)
    for line in fixtures.get("fixtures", "").splitlines():
        if "=FAIL" in line:
            print(line.split("=FAIL")[0], "failed")
    cases = fixtures.get('fixtures', '').splitlines()
    if game.get('status') != 'complete' or not game.get('replay') or not game.get('trace'):
        sys.exit('Seed 1 did not complete and replay')
    if not cases or not all('=PASS' in case for case in cases):
        sys.exit('Missing or failed scripted cases')
finally:
    worker.close()
