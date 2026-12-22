# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/agentwr.py (via experiments/recovered/scratch); counts per-agent win rates in room logs (uncommitted scratch); copied into this record 2026-12-21.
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
