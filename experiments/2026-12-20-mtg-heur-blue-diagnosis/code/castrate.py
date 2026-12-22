# Copied verbatim from the session scratchpad (recovered/scratch/619014157578/scratchpad/castrate.py), 2026-12-20 21:59 local; never committed. Per card: drawn, cast (public), wins when cast, wins when stuck.
import json,sys,collections
from pathlib import Path
sys.path.insert(0,'tools')
import text_value as tv
db=tv.db()
def col(n):
    f=tv.face(n); c=(f or {}).get('color') or (f or {}).get('colors') or []
    return ''.join(sorted(set(c)))
S=collections.defaultdict(lambda:[0,0,0,0])  # drawn, cast, win_cast, win_stuck
for line in open(sys.argv[1]):
    r=json.loads(line)
    for m in r['matches']:
        for g in m['games']:
            if g.get('winner') is None: continue
            for p in (0,1):
                won = g['winner']==g['seats'][p]
                pub=set(g['public'][p])
                for n in set(g['drawn'][p]):
                    s=S[n]; s[0]+=1
                    if n in pub: s[1]+=1; s[2]+=won
                    else: s[3]+=won
json.dump({k:v for k,v in S.items()},open(sys.argv[2],'w'))
