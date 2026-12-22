"""Price of a stale scorer: build the final drafter's pools for player X's scorer, score the decks with an INDEPENDENT fit of the late play nets."""
import sys,time; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools")
from data import *; import greedy_build as gb; from scorer_gen import full
names=json.load(open(S+"names.json")); W=dict(np.load(S+"weights.npz")); t=time.time()
G=np.load(S+"ppo_games.npy",mmap_mode="r"); it=G[:,0]; m=((it>=1200)&(it<1600)|(it>=1800))&(G[:,3]+G[:,4]==0)&(G[:,5]>=0); g=np.asarray(G[m]); X0=np.load(S+"X0.npy")
f=S+"w-judge-late.npy"
if not os.path.exists(f): np.save(f,lr.fit(X0,g[:,1],g[:,2],g[:,5].astype(float),C=0.1))
C_=np.load(f); print("independent late judge fitted on",len(g),"games",round(time.time()-t),"s")
def builder(w):
    b=gb.Builder(D+"bridge/s-current.json"); b.w={n:float(w[i]) for i,n in enumerate(names)}; b.land_w=0.0; nC=len(names); b.color_w=[float(x) for x in w[nC:nC+6]]; o=nC+6; sh=[]
    for (fi,up,_),(fn,u) in zip(b.shape,lr.sf.SHAPE): assert gb.FEATURES[fi]==fn; sh.append((fi,list(u),[float(x) for x in w[o:o+len(u)+1]])); o+=len(u)+1
    b.shape=sh; return b
def model(p):
    m=json.loads(open(p).read())["model"]; w=[m["weights"].get(n,0.0) for n in names]+[m["colors"].get(str(k),0.0) for k in range(6)]; by={q["feature"]:q["w"] for q in m.get("shape",[])}
    for fn,u in lr.sf.SHAPE: w+=by.get(fn,[0.0]*(len(u)+1))
    return np.array(w+[0.0])
W.update({"s0 (run's first)":model(D+"bridge/s0.json"),"s-current (run's last)":model(D+"bridge/s-current.json")})
P=[];H=[]
for l in open(D+"bridge/phase0/self-j7d1.jsonl"):
    r=json.loads(l)
    for a,p,d in zip(r["agents"],r["picks"],r["decks"]):
        if "pick=" in a: P.append([x["card"] for x in p]); H.append(d)
    if len(P)>=3000: break
dk={k:lr.feats([full(builder(w).build(p)[1],gb.CARDS) for p in P])[0]@C_[:-1] for k,w in W.items()}; dk["heuristic builder"]=lr.feats(H)[0]@C_[:-1]
ref=dk["PPO i1600-1800 (160k)"]; print(f"{len(P)} pools of the final drafter; win rate against the deck built for the late net's own scorer (same pool), judged by the independent late fit")
for k,v in dk.items(): q=1/(1+np.exp(-(v-ref))); print(f"  built for {k:28s} {q.mean():.4f} +-{1.96*q.std()/len(q)**.5:.4f}   cost {100*(.5-q.mean()):+.2f} points")
print(round(time.time()-t),"s")
