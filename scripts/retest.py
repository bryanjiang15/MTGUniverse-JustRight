"""Check the seed 198 repair in Chromium and compare all 200 paired traces."""
import gzip
import json
from probe import browser, ROOT
from check import rows

dest = ROOT / 'results'
native = rows(dest/'sa-198-after.json.gz')[0]
before = rows(dest/'sa-198-before.json.gz')[0]
assert before['status'] == 'stuck' and before['trace'] == native['trace'][:392]
assert native['replay'] and native['status'] == 'complete'
with browser('sa') as page:
    assert 'cold_ms' in page.evaluate('call(null)')
    web = page.evaluate("call(['audit',198,1])")
    assert web['status'] == 'complete' and web['replay'] and native['trace'] == web['trace']
    with gzip.GzipFile(dest/'sa-198-web.json.gz','wb',mtime=0) as f:
        f.write(json.dumps(web, separators=(',',':')).encode())
    assert page.evaluate("call(['fixtures',1,0])")['fixtures'] == rows(dest/'sa-web.jsonl')[0]['fixtures']['fixtures']
old, new = [rows(dest/sub/'sa-sustained.jsonl.gz')[-1] for sub in ('','retest')]
assert old['attempted'] == new['completed'] == new['attempted'] == 200
changed = [a[0] for a,b in zip(old['raw'],new['raw']) if a[:5] != b[:5]]
assert changed == [198], changed
print('All 200 completed. Only seed 198 changed. Browser replay and fixture groups matched.')
