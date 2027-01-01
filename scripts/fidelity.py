import sys, subprocess, json, gzip, csv, collections, html, select
from pathlib import Path
from cases import cases, DATA
from pool import selection, decks
from extended import extended
import traceback
errors = []

mode, candidate, *filters = sys.argv[1:]
focus = next(iter(filters),'')
out = Path('out/evaluation')
out.mkdir(exist_ok=True,parents=True)
pool = selection(Path('out/oracle.gz'))
rows = cases()
if focus:
    rows = {k:r for k,r in rows.items() if focus in (k,r['category'])}
    if not rows: raise ValueError(focus)
results = {}
report = ['# Fidelity v1 — selection pending','', 'Matches cover listed assertions only. Missing steps require investigation. All expanded decks blocked pending behavior validation.','']
with (out/'coverage.csv').open('w',newline='',encoding='utf8') as f:
    writer = csv.writer(f)
    writer.writerow(['engine','name','available','parsed','loaded','error','behavior'])
    for engine in (['phase','sa'] if candidate=='both' else [candidate]):
        exe=Path(engine)/'target/release/fidelity'
        if not exe.exists() or not (out/(engine+'.built')).exists():
            report.append(engine+' build unavailable')
            continue
        proc=None
        def send(req):
            global proc
            if req['op']=='run' and proc.poll() is not None:
                start()
            proc.stdin.write(json.dumps(req).encode()+b'\n')
            proc.stdin.flush()
            if not select.select([proc.stdout],[],[],45)[0]:
                proc.kill()
                return {'error':'PERFORMANCE_TIMEOUT'}
            line=proc.stdout.readline()
            return json.loads(line) if line else {'error':'ENGINE_CRASH'}
        def start():
            global proc
            proc=subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
            return send(dict(op='load',cards=pool))['cards']
        load=start()
        (out/f'{engine}-load.json').write_text(json.dumps(load))
        for c in pool:
            x=load[c['name']]
            writer.writerow([engine,c['name'],x.get('available',bool(c['atomic'])),x['parsed'],x['loaded'],x.get('error'),'NOT_TESTED'])
        f.flush()
        data=results[engine]={}
        with gzip.open(out/f'{engine}.jsonl.gz','wt') as raw:
            for key,row in rows.items():
                if proc.poll() is not None: start()
                res=send(row['request'])
                raw.write(json.dumps([key,res])+'\n')
                states=res.get('states',[])
                diff={}
                for field,want in row['expected'].items():
                    i,name=field.split('.',1)
                    got=states[int(i)].get(name) if int(i)<len(states) else None
                    if (got if isinstance(got,str) else json.dumps(got,separators=(',',':'))) != want:
                        diff[field]=[want,got]
                err=res.get('error') or ''
                status='INCONCLUSIVE' if err or diff else 'MATCH'
                if 'unsupported card' in err.lower().replace('_',' '): status='UNSUPPORTED_CARD'
                for label in ['ENGINE_CRASH','PERFORMANCE_TIMEOUT']:
                    if label in err: status=label
                data[key]=dict(status=status,error=err,diff=diff)
        stats=collections.Counter(x['status'] for x in data.values())
        report.extend([f'## {engine}',str(dict(stats)), '',f"Loaded {sum(x['loaded'] for x in load.values())} / {len(pool)}",''])
        if not focus and mode!='quick':
            with (out/f'{engine}-perf.jsonl').open('w') as perf:
                for n in [10,25,50]:
                    for repeat in range(3):
                        req=dict(rows['stack01']['request'],steps=[],measure=True,samples=30,
                            retain=n==10 and mode=='full')
                        req['cards']=req['cards']+[['b'+(str(i) if i>1 else ''),'Grizzly Bears'] for i in range(1,n)]
                        if proc.poll() is not None: start()
                        res=send(req)
                        print(json.dumps([n,repeat,res]),file=perf,flush=True)
        try:
            extended(engine,out,rows,load,pool,send,mode,focus)
        except Exception:
            errors.append(engine)
            (out/f'{engine}-error.txt').write_text(traceback.format_exc())
        proc.kill()
        proc.wait()
        (out/'comparison.json').write_text(json.dumps(results,indent=2))
report.extend(['## Reproduce',f'python scripts/fidelity.py {mode} {candidate} {focus}','','| ID | '+' | '.join(results)+' |','|---|'+'---|'*len(results)])
for key in rows:
    report.append('| '+key+' | '+' | '.join(d[key]['status'] for d in results.values())+' |')
md='\n'.join(report)
(out/'report.md').write_text(md)
charts=''.join(f'<p>{e} matches <meter max="{len(rows)}" value="{sum(x["status"]=="MATCH" for x in d.values())}"></meter></p>' for e,d in results.items())
(out/'report.html').write_text('<meta charset=utf-8><style>body{margin:3em;font:16px system-ui}meter{width:300px}</style>'+charts+'<pre>'+html.escape(md)+'</pre>')
if errors:
    sys.exit(f'Extended probes failed for {errors}')
