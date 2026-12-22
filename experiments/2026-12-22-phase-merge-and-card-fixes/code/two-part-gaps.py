import json
p=json.load(open('mtg/data/draft-pools.json')); d=p.get('dsk') or p.get('DSK')
s=json.dumps(d)
import re
print(sorted(set(re.findall(r'"name": "([^"]*(?:Gym|Greenhouse|Promising Stairs|Underwater Tunnel)[^"]*)"',s))))
for n,q in(('base','mtg/phase.nosync'),('fix','mtg/phase-wt.nosync/ori')):
    c={x['card_name']:x['supported'] for x in json.load(open(q+'/client/public/coverage-data.json'))['cards']}
    card=json.load(open(q+'/client/public/card-data.json'))
    bad=[]
    for code,pool in p.items():
        for nm in sorted(set(re.findall(r'"name": "([^"]* // [^"]*)"',json.dumps(pool)))):
            a,b=nm.split(' // ')[:2]
            if c.get(a) and c.get(b) is False: bad.append((code,nm))
    print(n,len(bad),[x for x in bad if x[0].lower() in('dsk','ori','fdn')],bad[:6])
