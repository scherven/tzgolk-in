"""Filters that ask a creature-only quality of a list of card types. quals.py POOL.jsonl"""
import json,sys
C=('keywords','not_keywords','power','toughness')
S=('pt_either','pt_total','toughness_over_power','pt_equal','power_over_base','bound','stat_span','greatest','different_powers','counter')
T={}
rows=[json.loads(l) for l in open(sys.argv[1])]
def setq(v): return v not in (None,False,[],[0,0],0,'')
def walk(o,f):
    if isinstance(o,dict):
        if 'any_types' in o and 'not_keywords' in o: f(o)
        for v in o.values(): walk(v,f)
    elif isinstance(o,list):
        for v in o: walk(v,f)
users={}
for r in rows:
    if r['kind']=='card':
        def g(o,r=r):
            if isinstance(o,dict):
                for k,v in o.items():
                    if isinstance(v,int) and not isinstance(v,bool): users.setdefault((k,v),set()).add(r['name'])
                    g(v)
            elif isinstance(o,list):
                for v in o: g(v)
        g(r['v'])
for r in rows:
    def f(o):
        if not o['any_types']: return
        q=[k for k in C if setq(o[k])]+['s.'+k for k in S if setq(o['status'].get(k))]+(['same'] if o['same'] else [])
        if q:
            u=[r.get('name')] if r['kind']=='card' else [x for (k,i),s in users.items() if i==r['i'] and k in('Filtered','GraveyardCard','filter','SpellFiltered') for x in s][:12]
            print(r['kind'],r['i'],'types',o['any_types'],q,'or' if o['or'] else '',u)
    walk(r['v'],f)
