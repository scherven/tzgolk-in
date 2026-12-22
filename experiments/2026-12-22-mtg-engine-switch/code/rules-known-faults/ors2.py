"""Alternatives ("A or B with ...") whose sides ask different qualities. ors.py POOL.jsonl"""
import json,sys,re
rows=[json.loads(l) for l in open(sys.argv[1])]
N=['artifact','battle','creature','enchantment','instant','kindred','land','planeswalker','sorcery']
SKIP={'types','any_types','subtypes','or','relation','who'}
def flat(f):
    out={}
    for k,v in f.items():
        if k in SKIP: continue
        if k=='status':
            for a,b in v.items():
                if b not in (None,False,[],0): out['s.'+a]=json.dumps(b)
        elif v not in (None,False,[],[0,0],0,'Any'): out[k]=json.dumps(v)
    return out
def ty(f):
    s=[n for i,n in enumerate(N) if f['types']>>i&1]; a=[n for i,n in enumerate(N) if f['any_types']>>i&1]
    return '+'.join(s)+('/'.join(a))+(' sub%s'%f['subtypes'] if f['subtypes'] else '')
found={}
def walk(o,cb):
    if isinstance(o,dict):
        if 'any_types' in o and 'not_keywords' in o and o['or']:
            sides=[];x=o
            while x: sides.append(x); x=x['or']
            fl=[flat(s) for s in sides]
            if any(f!=fl[0] for f in fl): cb(sides,fl)
            for k,v in o.items():
                if k!='or': walk(v,cb)
            return
        for v in o.values(): walk(v,cb)
    elif isinstance(o,list):
        for v in o: walk(v,cb)
tables={'filter':{},'ability':{},'condition':{}}
for r in rows:
    res=[]
    walk(r['v'],lambda s,f:[1 for a in f if a.keys()&{'colors','not_colors','supertypes','not_supertypes','not_types','not_subtypes'}] and res.append(' || '.join(ty(a)+' '+json.dumps(b) for a,b in zip(s,f))))
    if res: found[(r['kind'],r['i'])]=(r.get('name'),res)
# filter users by resolving references in cards and their abilities
keys={'Filtered','SpellFiltered','filter','SpellOr','PermanentOrSuspended','PermanentOrGraveyard','Group','Batch','grave','exile'}
use={}
def refs(o,name):
    if isinstance(o,dict):
        for k,v in o.items():
            if k in keys and isinstance(v,int) and not isinstance(v,bool): use.setdefault(v,set()).add(name)
            refs(v,name)
    elif isinstance(o,list):
        for v in o: refs(v,name)
for r in rows:
    if r['kind'] in('card','ability'): refs(r['v'],r.get('name') or 'ability %d'%r['i'])
for (k,i),(n,res) in found.items():
    for x in dict.fromkeys(res): print(k,i,n or sorted(use.get(i,[]))[:5] if k=='filter' or n else '',':',x)
