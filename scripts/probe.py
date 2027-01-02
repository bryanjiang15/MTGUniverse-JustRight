"""Cold and hot, same protocol on a native process and a dedicated WASM worker."""
import argparse
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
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
        if engine != 'phase': raise ValueError('Only Phase is supported')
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
    if engine != 'phase': raise ValueError('Only Phase is supported')
    from playwright.sync_api import sync_playwright
    files = ROOT / 'out' / engine
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=shutil.which('chromium'), headless=True)
        page = chrome.new_page()
        urls = {'/worker.js': ROOT / 'scripts/worker.js', '/probe.js': files / 'probe.js',
                '/probe_bg.wasm': files / 'probe_bg.wasm'}

        # Serve the same assets to each engine without transporting the binary
        # through Playwright's request interception and JSON serialization.
        class Assets(BaseHTTPRequestHandler):
            def do_GET(self):
                if self.path != '/' and self.path not in urls:
                    self.send_error(404)
                    return
                src = urls.get(self.path)
                index = b'<title>M0</title><link rel="icon" href="data:,">'
                self.send_response(200)
                self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
                self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
                self.send_header('Cache-Control', 'no-store')
                mime = 'application/wasm' if self.path.endswith('.wasm') else 'text/javascript'
                self.send_header('Content-Type', mime if src else 'text/html')
                self.send_header('Content-Length', str(src.stat().st_size if src else len(index)))
                self.end_headers()
                if src:
                    with src.open('rb') as f:
                        shutil.copyfileobj(f, self.wfile)
                else:
                    self.wfile.write(index)

        server = ThreadingHTTPServer(('127.0.0.1', 0), Assets)
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            page.goto(f'http://127.0.0.1:{server.server_port}/')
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
            yield page
        finally:
            server.shutdown()
            server.server_close()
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
    parser.add_argument('engine', choices=['phase'])
    parser.add_argument('target', choices=['native', 'web'])
    parser.add_argument('--dest', type=Path, default=ROOT / 'results')
    args = parser.parse_args()
    args.dest.mkdir(parents=True, exist_ok=True)
    with (args.dest / f'{args.engine}-{args.target}.jsonl').open('w') as out:
        failed = False
        for r in range(3):
            data = probe(args.engine, args.target == 'web', r, args.dest)
            failed |= not data.get("games")
            print(json.dumps(data, separators=(',', ':')), file=out, flush=True)
            print(r, data.get('cold'), [x.get('status') for x in data.get('games', [])], flush=True)
        if failed:
            raise SystemExit('Missing games in one or more repeats. Inspect raw startup records.')
