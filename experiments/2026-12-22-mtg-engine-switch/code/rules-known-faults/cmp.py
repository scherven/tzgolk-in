"""What changed between two pool dumps. cmp.py A B"""
import json,sys
a,b=[{(r['kind'],r.get('name') if r['kind']=='card' else r['i']):r for r in map(json.loads,open(p))} for p in sys.argv[1:3]]
def clean(o):
    if isinstance(o,dict): return {k:clean(v) for k,v in o.items() if not(k=='must_find' and v is False)}
    if isinstance(o,list): return [clean(x) for x in o]
    return o
print('only in A',[k for k in a if k not in b][:20],'only in B',[k for k in b if k not in a][:20])
n=0
for k in a:
    if k in b and clean(a[k]['v'])!=clean(b[k]['v']):
        n+=1; print(k, '' if len(sys.argv)<4 else (json.dumps(a[k]['v'])[:1500],json.dumps(b[k]['v'])[:1500]))
    if k in b and a[k].get('text')!=b[k].get('text'): print('TEXT',k)
print(n,'changed')
