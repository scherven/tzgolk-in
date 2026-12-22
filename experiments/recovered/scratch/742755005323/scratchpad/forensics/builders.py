import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools")
from data import *; from greedy import Model,C; from collections import Counter
import importlib.util
sp=importlib.util.spec_from_file_location("sg","/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/scorer_gen.py"); sg=importlib.util.module_from_spec(sp); sp.loader.exec_module(sg)
m=Model(D+"bridge/s-current.json"); H=[];G=[];who=[];room=[]
for l in open(D+"bridge/phase0/self-j7d1.jsonl"):
    r=json.loads(l)
    for a,p,d,e in zip(r["agents"],r["picks"],r["decks"],r["build_errors"]):
        pool=[x["card"] for x in p]; g=sg.full(m.build(pool)[1],C); H.append(d); G.append(g); who.append("pick=" in a); room.append(r["room"])
    if len(H)>=4000*8//7: break
who=np.array(who); print(len(H),"pools;",who.sum(),"by the final drafter; deck sizes",Counter(map(len,H)),Counter(map(len,G)))
W=dict(np.load(S+"weights.npz")); XH,XG=lr.feats(H)[0],lr.feats(G)[0]
names=json.load(open(S+"names.json"))
for k in ("PPO i0-200 (160k)","PPO i1600-1800 (160k)","gae08 argmax labels (160k)"):
    w=W[k][:-1]; d=(XG@w-XH@w)[who]; print(f"{k:28s} predicted win rate of the greedy build over the heuristic build of the same pool: {(1/(1+np.exp(-d))).mean():.3f}   (share of pools where greedy is predicted better {np.mean(d>1e-9):.2f})")
ov=[sum((Counter(c for c in h if not C[c]['basic'])&Counter(c for c in g if not C[c]['basic'])).values())/sum(not C[c]['basic'] for c in g) for h,g,w in zip(H,G,who) if w]; print("mean share of nonbasic cards in common",round(np.mean(ov),3),"; same deck",round(np.mean(np.array(ov)==1),3))
def st(ds): 
    f=lambda d:[sum(C[c]["land"] for c in d),sum(C[c]["creature"] for c in d),np.mean([C[c]["mv"] for c in d if not C[c]["land"]]),sum((not C[c]["land"]) and C[c]["mv"]<=2 for c in d),sum((not C[c]["land"]) and C[c]["mv"]>=5 for c in d),len({k for c in d if not C[c]["land"] for k in range(5) if C[c]["colors"]>>k&1}),sum(C[c]["land"] and not C[c]["basic"] for c in d)]
    return np.mean([f(d) for d in ds],0).round(2)
ix=np.flatnonzero(who); print("lands, creatures, mean mv, cheap, expensive, colours, nonbasic lands\n  heuristic",st([H[i] for i in ix]),"\n  greedy   ",st([G[i] for i in ix]))
a=Counter(c for i in ix for c in G[i]);a.subtract(Counter(c for i in ix for c in H[i])); q=a.most_common(); print("greedy plays more:",[(c,round(n/len(ix),2)) for c,n in q[:12]]); print("greedy plays less:",[(c,round(n/len(ix),2)) for c,n in q[-12:]])
ix=ix[:4000]; rows=[]
for i in ix: rows+=[H[i],G[i]]
open(S+"decks-builders.jsonl","w").write("\n".join(json.dumps({"deck":d}) for d in rows)+"\n"); print("wrote",len(rows),"decks (even lines heuristic build, odd lines greedy build of the same pool)")
