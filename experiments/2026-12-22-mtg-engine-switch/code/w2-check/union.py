"""Adds up the runs: decisions, rows, what is rare; bytes with one value in all of them."""
import json,glob,sys,collections
def places(t): return {x.split('=')[0]:x for x in t.split()}
tot=collections.Counter(); by=collections.defaultdict(collections.Counter); rare=collections.Counter(); q=collections.Counter(); cant=collections.Counter(); opt=collections.Counter()
nv={}
for f in sorted(glob.glob(sys.argv[1] if len(sys.argv)>1 else 'big/*.json')):
    j=json.loads(open(f).readline()); name=f.split('/')[-1].split('-1')[0]
    for k in ('games','decisions','rows','bent','as_in_game','judged','refused','steps','as_floor','advised','struck','unnamed','wrong','dropped_numbers','positions'): tot[k]+=j[k]; by[name][k]+=j[k]
    for c,k in ((rare,'rare'),(q,'questions'),(cant,'cant'),(opt,'options')): c.update(j[k])
    for s in ('seen','seen_bent'):
        for part,t in j[s]['never_varied'].items():
            p=places(t); key=(s,part)
            # The same value in every run, else it varied between them.
            nv[key]=p if key not in nv else {k:v for k,v in nv[key].items() if p.get(k)==v}
print(dict(tot))
for n,c in by.items(): print(n,dict(c))
print('rare',dict(rare)); print(len(q),'questions',dict(q)); print('cant',dict(cant)); print('options',dict(opt))
for part in ('obs','row','hidden'):
    a,b=nv[('seen',part)],nv[('seen_bent',part)]
    print(part,'one value in games:',len(a),'| still one with changed positions:',' '.join(v for k,v in a.items() if k in b))
    print('   only changed positions vary:',' '.join(v for k,v in a.items() if k not in b))
