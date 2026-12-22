"""sc.py NAME...: oracle text and compact parse of exact card keys (b17 card data)."""
import json,sys
d=json.load(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/b17/card-data.json'))
def strip(o):
    if isinstance(o,dict): return {k:strip(v) for k,v in o.items() if v not in (None,[],{},False) and k not in('trigger_zones','description')}
    if isinstance(o,list): return [strip(x) for x in o]
    return o
for k in sys.argv[1:]:
    c=d[k]; print('##',k,'|',c.get('mana_cost') and json.dumps(c['mana_cost'])[:120]); print(c['oracle_text'])
    for f in ('triggers','abilities','static_abilities','replacements'):
        for x in c.get(f) or []: print(' ',f[:4],json.dumps(strip(x))[:1500])
    print('  kw',json.dumps(strip(c.get('keywords')))[:400])
