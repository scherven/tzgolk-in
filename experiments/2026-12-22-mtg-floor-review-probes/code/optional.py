import json,re,sys
from collections import Counter
c=Counter(); tot=Counter()
for l in open(sys.argv[1]):
    e=json.loads(l)
    for g in e['matches'][0]['games']:
        D=g['decisions']
        for k,d in enumerate(D):
            t=d.get('t'); w=d.get('w') or []
            if not t or d['n']<2 or e['agents'][g['seats'][d['p']]]!='floor' or not t['waiting'].startswith('OptionalEffect') or len(w)!=len(t['options']): continue
            m=re.search(r'source_id: ObjectId\((\d+)\)',t['waiting']); i=int(m.group(1)) if m else None
            n=next((o['name'] for o in t['battlefield'] if o['id']==i),None)
            if not n:
                n='?'
                for dd in D[max(0,k-12):k+6]:
                    n=next((o['name'] for o in (dd.get('t') or {}).get('battlefield',[]) if o['id']==i),n)
            tot[n]+=1
            for o,x in zip(t['options'],w):
                if x==0: c[(n,'accept struck' if 'accept=true' in o else 'decline struck')]+=1
for k,v in sorted(c.items()): print(v,'of',tot[k[0]],*k)
print('never struck:',{k:v for k,v in tot.items() if not any(x[0]==k for x in c)})
