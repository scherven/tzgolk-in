import json
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
d=json.load(open(R+'phase.nosync/client/public/card-data.json'))
p=json.load(open(R+'data.nosync/draft-pools.json'))
print(sorted(p)); 
for s in ('fdn','dsk','khm'):
    x=p.get(s) or p.get(s.upper()); print(s, type(x), list(x)[:12] if x else None)
    if isinstance(x,dict):
        for k,v in x.items(): print('  ',k,type(v),(len(v) if hasattr(v,'__len__') else v), str(v)[:200])
for s in ('FDN','DSK','KHM'):
    print(s, sum(s in (c.get('printings') or []) for c in d.values()))
k=json.load(open(R+'data.nosync/human/dsk-cards.json')); print(len(k), [n for n in k if n.lower() not in d][:20])
from collections import Counter
print(Counter(tuple(sorted(k for k in c if k in('layout','back_face','face_name','faces','other_face','split','room'))) for c in d.values()))
allk=Counter(k for c in d.values() for k in c); print(allk)
