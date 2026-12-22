"""Per probe: how often each option was offered / struck / forced by the floor (weight 0 = struck)."""
import json,sys,re
from collections import Counter
want=sys.argv[2:]
for line in open(sys.argv[1],encoding='utf-8'):
    ev=json.loads(line); lab=ev['agents'][0].split(' | ')
    n=Counter(); s=Counter(); f=Counter(); ends=Counter(); notes=Counter()
    for m in ev['matches']:
        for g in m['games']:
            ends[(g.get('winner'),str(g['end'])[:40])]+=1
            for d in g['decisions']:
                if d['p']!=0: continue
                if d.get('a'): notes[d['a']]+=1
                if not d.get('t') or d['n']<2: continue
                ops=d['t']['options']; w=d.get('w') or []
                if len(w)!=len(ops): continue
                a=d.get('a') or ''
                for i,o in enumerate(ops):
                    k=d['t']['waiting'].split(' ')[0]+' | '+re.sub(r'\d{2,}','#',o)[:70]
                    n[k]+=1; s[k]+=w[i]==0
                    if a.startswith('floor:') and i==d['c']: f[k+' <- '+a]+=1
    print(f'\n### {lab[1]} | {lab[2]}\n  ends {dict(ends)}\n  notes {dict(notes)}')
    for k,v in n.items(): print(f'   struck {s[k]:3d}/{v:3d}  {k}')
    for k,v in f.items(): print(f'   FORCED {v}  {k}')
