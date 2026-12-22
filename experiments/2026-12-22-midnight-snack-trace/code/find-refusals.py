import json
from collections import Counter
def find(o,p=''):
    if isinstance(o,dict):
        if 'refusals' in o and o['refusals'] and 'Midnight Snack' in json.dumps(o['refusals']): yield p,o
        for k,v in o.items():
            if k!='refusals': yield from find(v,p+'/'+k)
    elif isinstance(o,list):
        for i,v in enumerate(o): yield from find(v,p+f'/{i}')
for l in open('data.nosync/ori-check/rooms-fix/set-FDN.jsonl'):
    if 'Midnight Snack' not in l: continue
    e=json.loads(l)
    for p,g in find(e):
        rs=[r for r in g['refusals'] if 'Midnight Snack' in json.dumps(r)]
        print('ROOM',e.get('room'),p,{k:(v if len(json.dumps(v))<300 else '...') for k,v in g.items() if k!='refusals'},len(rs))
        for r in rs[:1]+rs[-1:]: print(json.dumps(r)[:3000]);print()
        print(Counter((r.get('turn'),r.get('phase'),r.get('waiting'),r.get('error')) for r in rs).most_common(30))
