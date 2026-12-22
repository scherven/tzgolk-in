"""Library searches that ask nothing of the cards. searches.py POOL.jsonl"""
import json,sys
rows=[json.loads(l) for l in open(sys.argv[1])]
def bare(f):
    def e(v): return v in (None,False,[],[0,0],0,'Any')
    return all(e(v) for k,v in f.items() if k!='status') and all(e(v) for v in f['status'].values())
def walk(o,cb):
    if isinstance(o,dict):
        if 'Search' in o and isinstance(o['Search'],dict) and 'to' in o['Search']: cb(o['Search'])
        for v in o.values(): walk(v,cb)
    elif isinstance(o,list):
        for v in o: walk(v,cb)
for r in rows:
    def cb(s):
        m=s['more'] or {}
        b=bare(s['filter']); sb=[bare(f) for f,n in m.get('slots',[]) if not n]
        if (b and not s['name']) or any(sb):
            print(r['kind'],r['i'],r.get('name',''),{k:v for k,v in s.items() if k not in('filter','more') and v not in(None,False)},{k:v for k,v in m.items() if v not in(None,False,[])} if not sb else 'SLOTS')
    walk(r['v'],cb)
