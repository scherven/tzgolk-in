# Copied verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/scratchpad/agentwr.py), written 2026-12-20 23:17 local; never committed. Per-agent game win rate in rooms where the two agents differ. (Final version: labels are the last 60 characters.)
import json,sys,collections,math
for fn in sys.argv[1:]:
    W=collections.defaultdict(lambda:[0,0])
    for line in open(fn):
        r=json.loads(line); A=r['agents']
        for m in r['matches']:
            for g in m['games']:
                if g.get('winner') is None: continue
                a,b=g['seats']
                if A[a]==A[b]: continue
                for s in (a,b):
                    W[A[s]][0]+=1; W[A[s]][1]+= g['winner']==s
    print(fn)
    for k,(n,w) in W.items(): p=w/n; print('   %-60s %.3f ±%.3f (n=%d)'%(k[-60:],p,1.96*math.sqrt(p*(1-p)/n),n))
