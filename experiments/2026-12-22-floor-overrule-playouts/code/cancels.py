import json,sys
from collections import defaultdict
G=defaultdict(list); n=0
for l in open(sys.argv[1]):
    r=json.loads(l)
    if r.get('why')!='cancel' or 'options' not in r: continue
    d=50*(sum(r['z'][1])-sum(r['z'][0]))/len(r['z'][0]); n+=1
    fl=r['floor']; k='own' if fl.startswith('target my') else 'their' if fl.startswith('target their') else fl.split(':')[0]
    G[k].append(d)
    if n<=int(sys.argv[2]): print(f"{d:+6.1f} {r['at']['pending']} / {r['at']['casting']} | {'; '.join(f'{o[0][:45]} {o[1]:.2f} {o[2]}' for o in r['options'][:5])} | hand {len(r['at']['hand'])}")
for k,v in G.items(): print(k,len(v),round(sum(v)/len(v),1))
