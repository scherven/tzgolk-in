import json,sys
S='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/'
d=json.load(open(sys.argv[1]+'/card-data.json'))
cs=d if isinstance(d,list) else list(d.values())
def strip(o):
    if isinstance(o,dict): return {k:strip(v) for k,v in o.items() if v not in (None,[],False) and k not in('description','source_text')}
    if isinstance(o,list): return [strip(x) for x in o]
    return o
for n in sys.argv[2:]:
    for c in cs:
        if c.get('name')==n:
            print('=====',n)
            for k in('abilities','triggers','static_abilities','replacements'):
                for x in c.get(k) or []: print(' ',k,json.dumps(strip(x)).replace('"',''))
