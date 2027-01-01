"""Run a fresh M0 evaluation. No archived results enter the comparison."""
import argparse
import gzip
import json
import html
import subprocess
import sys
import time
from contextlib import nullcontext

import psutil
from probe import ROOT

OUT = ROOT / 'out/evaluation'


def run(label, *cmd, output=None):
    log = OUT / (label + '.log')
    start = time.monotonic()
    peak = 0
    print('Running', label, flush=True)
    with log.open('w') as err, (OUT / output).open('w') if output else nullcontext(err) as stdout:
        proc = psutil.Popen(cmd, cwd=ROOT, stdout=stdout, stderr=err)
        while proc.poll() is None:
            try:
                rss = sum(p.memory_info().rss for p in [proc, *proc.children(recursive=True)])
                peak = max(peak, rss)
            except psutil.NoSuchProcess:
                pass
            time.sleep(.25)
    seconds = time.monotonic() - start
    ok = proc.returncode == 0
    metrics.append((label, ok, seconds, peak / 2**20))
    if not ok:
        print(log.read_text()[-2000:], flush=True)
    report()
    return ok


def report():
    lines = ['# MTG Engine Evaluation', '', f'Run mode **{args.mode}**. Selection pending.',
             '', '| Stage | Result | Seconds | Sampled process tree peak MiB |',
             '|---|---|---:|---:|']
    for label, ok, seconds, mib in metrics:
        lines.append(f'| {label} | {"Pass" if ok else "FAIL"} | {seconds:.1f} | {mib:.1f} |')
    lines += ['', 'Peak RSS sums processes every 250 ms. Shared pages may count twice.',
              'Quick mode tests native execution only. See the logs for failed or skipped stages.']
    for path in sorted(OUT.glob('*-summary.md')):
        lines.extend(['', path.read_text()])
    body = '\n'.join(lines)
    (OUT / 'report.md').write_text(body + '\n')
    bars = ''.join(f'<p>{name} <meter max="{max(m[3] for m in metrics) or 1}" value="{mem}"></meter> {mem:.1f} MiB</p>'
                   for name, _, _, mem in metrics)
    (OUT / 'report.html').write_text('<meta charset="utf-8"><title>M0 evaluation</title>'
        '<h2>Sampled peak memory</h2>' + bars + '<pre>' + html.escape(body) + '</pre>')


def evaluate(engine):
    py = sys.executable
    def step(key, *cmd, **kwargs):
        return run(engine + '-' + key, *cmd, **kwargs)

    if not step('build', 'scripts/build.sh', engine, 'native'):
        return
    # Preserve the failure while collecting independent browser and scaling data.
    step('smoke', py, 'scripts/smoke.py', engine)
    if args.mode == 'quick':
        return
    dest = ('--dest', str(OUT))
    step('native', py, 'scripts/probe.py', engine, 'native', *dest)
    override = step('swap', py, 'scripts/swap.py', engine, output=engine+'-swap.jsonl')
    web = step('wasm', 'scripts/build.sh', engine, 'web')
    if web:
        step('browser', py, 'scripts/probe.py', engine, 'web', *dest)
        if override:
            step('web-swap', py, 'scripts/web_swap.py', engine, str(OUT),
                 output=engine+'-web-swap.jsonl')
    full = args.mode == 'full'
    arena = (py, 'scripts/arena.py', engine, *dest)
    step('arena', *arena, '--count', '1000' if full else '20', '--limit', '1800' if full else '60')
    if full:
        step('sustained', *arena, '--sustained', '--count', '10000', '--repeats', '1', '--limit', '5400')
    for path in OUT.glob(engine + '-*.jsonl.gz'):
        with gzip.open(path, 'rt') as f:
            for cell in map(json.loads, f):
                if 'goal' in cell and (cell['completed'] != cell['goal'] or cell['mismatch']):
                    metrics.append((path.name + ' incomplete or divergent', False, 0, 0))
    step('summary', py, 'scripts/summarize.py', engine, str(OUT), output=engine+'-summary.md')
    if web:
        step('check', py, 'scripts/check.py', engine, *dest)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('mode', choices=['quick','standard','full'])
    parser.add_argument('engine', choices=['phase','sa','both'])
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    if any(p.name != 'host.txt' for p in OUT.iterdir()):
        sys.exit('Use a fresh out/evaluation directory for each run')
    metrics = []
    for name in (['phase','sa'] if args.engine == 'both' else [args.engine]):
        evaluate(name)
    sys.exit(int(any(not m[1] for m in metrics)))
