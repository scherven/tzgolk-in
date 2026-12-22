# Copied verbatim from the session scratchpad (recovered/scratch/619014157578/scratchpad/abcolour.py), 2026-12-20 23:19 local; never committed. Head-to-head and per-colour win rate, timing seats vs plain seats.
import json,sys,collections,math
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools'); import text_value as tv
M={'White':'W','Blue':'U','Black':'B','Red':'R','Green':'G'}
cache={}
def cc(n):
    if n not in cache:
        f=tv.face(n) or {}
        basic='Basic' in json.dumps(f.get('card_type'))
        cache[n]='' if basic else ''.join(sorted(M[x] for x in f.get('color_identity') or []))
    return cache[n]
def cols(d):
    c=collections.Counter(cc(n) for n in d if len(cc(n))==1); return {k for k,v in c.items() if v>=3}
def ci(w,n): p=w/n; return '%.3f ±%.3f'%(p,1.96*math.sqrt(p*(1-p)/max(n,1)))
for fn in sys.argv[1:]:
    X=collections.defaultdict(lambda:[0,0]); C=collections.defaultdict(lambda:[0,0])
    for line in open(fn):
        r=json.loads(line); A=r['agents']; dc=[cols(d) for d in r['decks']]
        for m in r['matches']:
            for g in m['games']:
                if g.get('winner') is None: continue
                a,b=g['seats']
                for s in (a,b):
                    won=g['winner']==s; tag='timing' if 'timing' in A[s] else 'plain'
                    if A[a]!=A[b]: X[tag][0]+=1; X[tag][1]+=won
                    for c in dc[s]: C[(tag,c)][0]+=1; C[(tag,c)][1]+=won
    print('==',fn)
    for t in ('timing','plain'): print('  head-to-head',t,ci(X[t][1],X[t][0]),'n=%d'%X[t][0])
    for c in 'WUBRG': print('  ',c,'timing',ci(C[('timing',c)][1],C[('timing',c)][0]),'  plain',ci(C[('plain',c)][1],C[('plain',c)][0]))
