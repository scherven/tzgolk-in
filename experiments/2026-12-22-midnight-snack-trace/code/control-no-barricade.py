# Control for the Midnight Snack trace: in other games, is the same ability offered and accepted when the opponent has no Crystal Barricade?
import json,subprocess,random,time,concurrent.futures as cf
from collections import Counter
S='/private/tmp/claude-501/s/619014157578/scratchpad'
F='data.nosync/ori-check/rooms-fix/set-FDN.jsonl'
t0=time.time();games=[]
for l in open(F):
    if 'Midnight Snack' not in l: continue
    e=json.loads(l)
    for m in e['matches']:
        for g in m['games']:
            if g['seed']!=4849708079694450820 and 'Midnight Snack' in json.dumps(g['drawn']): games.append((e['room'],g['seed'],len(g['decisions'])))
def probe(t):
    if time.time()-t0>55: return ''
    return subprocess.run(['nice','-n','15','./target.nosync/release/room','probe',f'{S}/room{t[0]}.jsonl','--seed',str(t[1]),'--room',str(t[0]),'--at',str(t[2])],capture_output=True,text=True).stdout
def bf(o): return [x for x in o.splitlines() if x.startswith('  bf ')]
with cf.ThreadPoolExecutor(4) as ex:
    p1=[(r,s,int(n*f)) for r,s,n in games for f in (.55,.75,.97)]
    hit={}
    for t,o in zip(p1,ex.map(probe,p1)):
        if any('Midnight Snack' in x for x in bf(o)): hit.setdefault(t[:2],[]).append(t[2])
    print('games with Snack in play:',hit)
    n={(r,s):n for r,s,n in games}
    p2=[(r,s,k) for (r,s),ks in hit.items() for k in range(max(0,min(ks)-40),n[(r,s)])]
    random.Random(1).shuffle(p2)
    c=Counter();k=0;ex1=None
    for t,o in zip(p2,ex.map(probe,p2)):
        if not o: continue
        k+=1
        for line in o.splitlines():
            if 'ActivateAbility' in line and 'Midnight Snack' in line:
                bar=any('Crystal Barricade' in x for x in bf(o))
                c[('barricade' if bar else 'no barricade','refused' if 'REFUSED' in line else 'accepted')]+=1; ex1=ex1 or (t,line.strip())
print('probed',k,'of',len(p2),dict(c),ex1)
