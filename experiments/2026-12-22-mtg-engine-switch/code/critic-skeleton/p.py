import json
d=json.load(open('mtg/data.nosync/draft-pools.json'))
print(type(d), list(d)[:5] if isinstance(d,dict) else len(d))
f=d.get('FDN') or d.get('fdn') or d.get('sets',{}).get('FDN')
print(type(f), list(f)[:10] if isinstance(f,dict) else f[:3])
if isinstance(f,dict):
    for k,v in f.items(): print(k, str(v)[:200])
