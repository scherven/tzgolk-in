# rest.py SEEDS : what strict.jsonl holds beyond the kinds already judged, compact; counts of those
import json,sys,collections,re
M='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/engines/notes/merge/r1t1-seed'
c=collections.Counter(); rest=[]
def strip(v,*w):
    o=[]
    for x in v:
        for a in w: x=x.replace(a,'')
        o.append(x.replace('<>','').replace(',>','>').replace('<,','<').strip())
    return sorted(o)
seen=set()
for s in sys.argv[1].split(','):
    for l in open(M+s+'/strict.jsonl'):
        try: d=json.loads(l)
        except Exception: continue
        w=d['what']; lab=d['label']; a,p=d.get('a',[]),d.get('p',[])
        j=' '.join(a+p)
        k=None
        if w in('payment only','random cards only','random, not compared','random cards only cut') or w.startswith('only in A, a choice') or w.startswith('search cut'): k=w
        elif 'activate Heartfire Immolator' in lab: k='IMM'
        elif strip(a,' stun=1',' stun=2')==strip(p,' stun=1',' stun=2') and 'stun=' in ' '.join(a): k='STUN'
        elif 'activate Chandra, Flameshaper' in lab and ('loyalty' in j or 'damage' in j or 'grave' in j) and d.get('np'): k='CHANDRA -4'
        elif w=='only in A' and d.get('na')==1 and strip(a,',~new','~new,','~new')==strip(p,',~new','~new,','~new'): k='LEGEND ~new'
        elif strip(a,',~new','~new,','~new')==strip(p,',~new','~new,','~new'): k='SWAP ~new'
        elif w=='only in A' and 'Curator of Destinies' in lab: k='CURATOR'
        elif 'activate Midnight Snack' in lab+j and w in('option only in P','phase problem'): k='SNACK'
        if k: c[k]+=1; continue
        q=(s,d['id'],w,tuple(a),tuple(p))
        if q in seen: continue
        seen.add(q); rest.append((s,d))
print(dict(c)); print(len(rest))
for s,d in rest: print(s,d['id'],d['what'],d.get('kind'),'|',d['label'][-120:],'| A:',' ; '.join(d.get('a',[]))[:330],'| P:',' ; '.join(d.get('p',[]))[:330],'|',d.get('common'),d.get('na'),d.get('np'))
