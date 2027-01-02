"""Additional M0.5 experiments. Never treat a load or observation as deck approval."""
from collections import Counter, defaultdict
import csv
import gzip
import json
import random
import time
from pathlib import Path

from cases import parse
from pool import decks
from probe import browser, Native


def controls(engine, out):
    worker = Native(engine)
    try:
        with gzip.open(out/f'{engine}-controls.jsonl.gz','wt') as f:
            for pair in ['00','01','10','11']:
                for starter in [0,1]:
                    for seed in (7,31,73):
                        mode = f'control-{pair}{starter}'
                        game = worker.call(mode,seed,0)
                        f.write(json.dumps([mode,game])+'\n')
    finally:
        worker.close()


def workload():
    boards = {
        'triggers': ('a=Soul Warden+Essence Warden+Soul Warden;ah=Memnite', 'cast ah;pass;pass'),
        'layers': ('a=Glorious Anthem+Honor of the Pure+Serra Angel+Levitation+Gravitational Shift;ah=Shock;manaA=R','inspect'),
        'payments': ('manaA=UUUWWWRRGG;ah=Revitalize+Counterspell+Day of Judgment+Lightning Strike;al=Island+Plains','inspect'),
        'blocks': ('a=Grizzly Bears+Hill Giant;b=Memnite+Grizzly Bears+Hill Giant','attack a a2;blockers'),
        'choice': ('ah=Opt;manaA=U;al=Mountain+Island+Plains','cast ah;resolve'),
        'world': ('ah=Shock+Mountain;bh=Counterspell+Negate;al=Forest+Plains;bl=Island+Mountain;manaA=R','inspect'),
        'stack': ('ah='+'+'.join(['Shock']*8)+';manaA=RRRRRRRR',
                  ';'.join('cast ah'+(str(i) if i>1 else '')+' B' for i in range(1,9)))
    }
    for key,(pos,steps) in boards.items():
        yield key,dict(parse(f'stack99|117|{pos}|{steps}|0.lifeA=20|benchmark|benchmark')['request'],
                       id='bench-'+key, measure=True, samples=12)


def random_cases():
    # A known lethal threshold, colored pump and removal in either stack order.
    for seed in range(48):
        rng=random.Random(seed)
        card,toughness=rng.choice([('Memnite',1),('Grizzly Bears',2),('Hill Giant',3)])
        burn,dmg=rng.choice([('Shock',2),('Lightning Bolt',3)])
        spells=['cast ah a','cast ah2 a']
        rng.shuffle(spells)
        dead=spells[-1]=='cast ah a' and dmg>=toughness
        text=(f'stack99|608.2b 704.5g|a={card};ah={burn}+Giant Growth;manaA=RG|'
              +';'.join(spells)+';resolve|1.stack=1 2.stack=2 3.agCount='+str(2+dead)
              +'|reverse LIFO|burn and pump')
        r=parse(text)
        r['request'].update(seed=seed,id=f'random-{seed}')
        yield r


def same_trace(a,b):
    if not a.get('states') or not b.get('states'):
        return 'UNAVAILABLE'
    for key in ('states','error'):
        if a.get(key)!=b.get(key):
            return 'DIFFERENT_'+key
    for field in ('action','actor','menu','rejected','replay'):
        if [x.get(field) for x in a['trace']] != [x.get(field) for x in b['trace']]:
            return 'DIFFERENT_'+field
    return 'PARTIAL' if a.get('error') else 'MATCH'


def browser_run(engine,out,pool,rows, *, focused=False):
    native=dict(map(json.loads,gzip.open(out/f'{engine}.jsonl.gz')))
    with browser(engine) as page, gzip.open(out/f'{engine}-browser.jsonl.gz','wt') as raw:
        def call(req):
            return page.evaluate('a=>call(a)', ['fidelity',json.dumps(req),0])
        tokens={}
        if engine=='sa':
            tokens={f.stem:f.read_text(encoding='utf8') for f in Path('vendor/sa/cards/tokenscripts').glob('*.txt')}
        def init():
            status=page.evaluate('call(null)')
            if 'status' in status:
                raise RuntimeError(status)
            loaded=call(dict(op='load',cards=pool,tokens=tokens))
            if 'cards' not in loaded:
                raise RuntimeError(str(loaded)[:200])
        init()
        parity={}
        if focused and engine == 'phase' and list(rows) == ['replacement17']:
            req = rows['replacement17']['request']
            with (out/'phase-prefixes.jsonl').open('w') as log:
                for n in range(len(req['steps']) + 1):
                    res = call(dict(req, steps=req['steps'][:n]))
                    print(json.dumps([n, {k: res.get(k) for k in
                          ('status', 'error', 'stack', 'bytes')}]), file=log, flush=True)
                    page.evaluate('w.terminate()')
                    init()
        for key,row in rows.items():
            res=call(row['request'])
            parity[key]=same_trace(native[key],res)
            raw.write(json.dumps([key,res])+'\n')
            if res.get('status'):
                init()
        (out/f'{engine}-parity.json').write_text(json.dumps(parity,indent=2))
        if engine == 'phase' and 'replacement17' in parity and parity['replacement17'] != 'MATCH':
            raise RuntimeError('Phase replacement17 browser replay failed. See phase-browser.jsonl.gz')
        if focused:
            return
        for key,request in workload():
            for i in range(3):
                result=call(request)
                raw.write(json.dumps([key,result])+'\n')
                if result.get('status'):
                    init()


def analyze(engine,out,rows,load):
    by_card=defaultdict(lambda:defaultdict(list))
    audit={}
    for key,res in map(json.loads,gzip.open(out/f'{engine}.jsonl.gz')):
        req=rows[key]['request']
        slots=dict(req['cards'])
        states=res.get('states',[])
        trace=res.get('trace',[])
        audit[key]=dict(offers=sum(a.get('offers',0) for a in trace),
            rejected=sum(len(a.get('rejected',[])) for a in trace),
            mutation=any(a.get('mutated') for a in trace),
            divergence=any(a.get('replay') is False for a in trace))
        for name in set(slots.values()):
            by_card[name]['present'].append(key)
        for i,step in enumerate(req['steps'],1):
            args=step.split()
            if i>=len(states) or len(args)<2 or args[0] not in ('cast','play','activate'):
                continue
            if args[1] in slots:
                by_card[slots[args[1]]][args[0]].append(key)
    (out/f'{engine}-audit.json').write_text(json.dumps(audit,indent=2))
    with (out/f'{engine}-behavior.csv').open('w',newline='',encoding='utf8') as f:
        writer=csv.writer(f)
        writer.writerow(['name','scenario','cast','play','activate','resolution certification'])
        for name in load:
            writer.writerow([name]+[' '.join(by_card[name][k]) for k in ['present','cast','play','activate']]+['unverified'])
    # No expansion interaction has received sign-off for arbitrary match play.
    gate={}
    for archetype,deck in decks().items():
        missing=[n for n in deck if not load[n]['loaded'] or load[n].get('error')]
        gate[archetype]=dict(admitted=False,missing=missing,unverified=sorted(set(deck)-set(missing)))
    (out/f'{engine}-validation.json').write_text(json.dumps(gate,indent=2))


def extended(engine,out,rows,load,pool,send,mode,focus):
    analyze(engine,out,rows,load)
    if focus:
        if mode != 'quick' and (out.parent/engine/'probe_bg.wasm').exists():
            browser_run(engine,out,pool,rows,focused=True)
        return
    controls(engine,out)
    with gzip.open(out/f'{engine}-random.jsonl.gz','wt') as raw:
        for row in random_cases():
            res=send(row['request'])
            actual=res.get('states',[])
            ok=not res.get('error') and len(actual)==4 and all(
                str(actual[int(k[0])].get(k[2:]))==v for k,v in row['expected'].items())
            raw.write(json.dumps([ok,row,res])+'\n')
    if mode=='quick':
        return
    import psutil
    with gzip.open(out/f'{engine}-complex.jsonl.gz','wt') as raw:
        for key,req in workload():
            for repeat in range(3):
                started=time.monotonic()
                before=sum(p.cpu_times().user for p in psutil.Process().children())
                res=send(req)
                after=sum(p.cpu_times().user for p in psutil.Process().children())
                raw.write(json.dumps([key,repeat,time.monotonic()-started,after-before,res])+'\n')
    if (out.parent/engine/'probe_bg.wasm').exists():
        browser_run(engine,out,pool,rows)
