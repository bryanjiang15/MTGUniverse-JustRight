"""Cold and hot, same protocol on a native process and a dedicated WASM worker."""
import argparse
import gzip
import json
import select
import shutil
import subprocess
import time
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class Native:
    def __init__(self, engine):
        self.exe = ROOT / engine / 'target/release' / (engine + '-probe')
        self.proc = None

    def close(self):
        if self.proc:
            self.proc.kill()
            self.proc.wait()
            self.proc.stdin.close()
            self.proc.stdout.close()
            self.proc = None

    def call(self, mode, seed, mask):
        start = time.perf_counter()
        if not self.proc:
            self.proc = subprocess.Popen([self.exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        try:
            self.proc.stdin.write(f'{mode} {seed} {mask}\n'.encode())
            self.proc.stdin.flush()
            if not select.select([self.proc.stdout], [], [], 30)[0]:
                self.close()
                return dict(status='timeout', seed=seed)
            line = self.proc.stdout.readline()
            ms = 1000 * (time.perf_counter() - start)
            return dict(json.loads(line), ms=ms)
        except (BrokenPipeError, ValueError) as err:
            self.close()
            return dict(status='crash', error=str(err), seed=seed)


@contextmanager
def browser(engine):
    from playwright.sync_api import sync_playwright
    files = ROOT / 'out' / engine
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=shutil.which('chromium'), headless=True)
        page = chrome.new_page()
        urls = {'/worker.js': ROOT / 'scripts/worker.js', '/probe.js': files / 'probe.js',
                '/probe_bg.wasm': files / 'probe_bg.wasm'}

        def serve(route):
            path = route.request.url.removeprefix('http://localhost/')
            headers = {'Cross-Origin-Opener-Policy': 'same-origin',
                       'Cross-Origin-Embedder-Policy': 'require-corp'}
            if not path:
                return route.fulfill(body='<title>M0</title>', content_type='text/html', headers=headers)
            src = urls['/' + path]
            mime = 'application/wasm' if path.endswith('wasm') else 'text/javascript'
            route.fulfill(path=src, content_type=mime, headers=headers)

        page.route('**/*', serve)
        page.goto('http://localhost/')
        page.evaluate("""() => {
          window.call = (msg) => new Promise(resolve => {
            const timeout = setTimeout(() => { w.terminate(); resolve({status:'timeout'}) },30000);
            const done = data => {clearTimeout(timeout); resolve(data)};
            if (!msg) window.w = new Worker('/worker.js', {type:'module'});
            w.onerror = e => done({status:'error',error:e.message});
            w.onmessage = e => done(e.data);
            if (msg) w.postMessage(msg);
          });
        }""")
        try:
            yield page
        finally:
            chrome.close()


def probe(engine, web, repeat, dest):
    data = {}
    if web:
        context = browser(engine)
        page = context.__enter__()
        data['cold'] = page.evaluate('call(null)')
        if 'status' in data['cold']:
            context.__exit__(None, None, None)
            return data

        def call(mode, seed, mask):
            return page.evaluate('args => call(args)', [mode, seed, mask])
    else:
        proc = Native(engine)
        call = proc.call
    try:
        data['first'] = call('micro', 1, 0)
        data['micro'] = [call('micro', 1, 0) for _ in range(3)]
        data['fixtures'] = call('fixtures', 1, 0)
        data['fixture_repeat'] = call('fixtures', 1, 0)
        data['games'] = []
        for i, mask in enumerate([0, 1, 2, 0]):
            row = call('audit', 1, mask)
            if repeat == 0:
                path = dest / f'{engine}-{"web" if web else "native"}-{i}.json.gz'
                with gzip.GzipFile(path, 'wb', mtime=0) as f:
                    f.write(json.dumps(row, separators=(',', ':')).encode())
            row.pop('audit', None)
            data['games'].append(row)
        # Time one warmed batch per configuration. Keep all raw counts.
        for mask in [0, 1]:
            data[str(mask)] = []
            for seed in range(1, 11):
                row = call('game', seed, mask)
                row.pop('trace', None)
                data[str(mask)].append(row)
        if web:
            data['cancel'] = page.evaluate("""async () => {
              let late=0;
              w.onmessage=()=>late++;
              w.postMessage(['audit',1,1]);
              w.terminate();
              const fresh=await call(null);
              const restored=await call(['game',1,0]);
              return {late,fresh,restored:restored.trace};
            }""")
            data['cancel']['matches'] = data['cancel'].pop('restored', None) == data['games'][0].get('trace', [])
    finally:
        if web:
            context.__exit__(None, None, None)
        else:
            proc.close()
    return data


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('engine', choices=['phase', 'sa'])
    parser.add_argument('target', choices=['native', 'web'])
    parser.add_argument('--dest', type=Path, default=ROOT / 'results')
    args = parser.parse_args()
    args.dest.mkdir(parents=True, exist_ok=True)
    with (args.dest / f'{args.engine}-{args.target}.jsonl').open('w') as out:
        for r in range(3):
            data = probe(args.engine, args.target == 'web', r, args.dest)
            print(json.dumps(data, separators=(',', ':')), file=out, flush=True)
            print(r, data.get('cold'), [x.get('status') for x in data.get('games', [])], flush=True)
