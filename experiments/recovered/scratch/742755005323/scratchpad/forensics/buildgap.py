"""Predicted value of the greedy builder over the heuristic builder, by who drafted the pool (independent late fit as judge)."""
import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools")
from data import *; import greedy_build as gb; from scorer_gen import full
C_=np.load(S+"w-judge-late.npy")[:-1]; b=gb.Builder(D+"bridge/s-current.json"); N=900; R={}
def seat0(f,lab,seat=0,need=""):
    P=[];H=[]
    for l in open(D+f):
        r=json.loads(l)
        for s in ([seat] if seat is not None else range(8)):
            if need in r["agents"][s]: P.append([x["card"] for x in r["picks"][s]]); H.append(r["decks"][s])
        if len(P)>=N: break
    g=lr.feats([full(b.build(p)[1],gb.CARDS) for p in P[:N]])[0]@C_; h=lr.feats(H[:N])[0]@C_; R[lab]=(g,h); q=1/(1+np.exp(-(g-h))); print(f"{lab:34s} {len(g)} pools: greedy over heuristic build {q.mean():.3f} +-{1.96*q.std()/len(q)**.5:.3f}",flush=True)
seat0("bridge/final/pod-joint.jsonl","final drafter (1 seat of 8)"); seat0("bridge/final/pod-pre.jsonl","pretrained picks (1 seat of 8)"); seat0("bridge/final/pod-gae08.jsonl","heuristic picks (1 seat of 8)")
def vs(a,c,k): x,y=R[a][k],R[c][k]; return (1/(1+np.exp(-(x[:,None]-y[None])))).mean()
F,P_,H_=list(R)
for t,k in (("both heuristic build",1),("both greedy build",0)): print(f"{t}: final vs heuristic picks {vs(F,H_,k):.3f}, pretrained vs heuristic picks {vs(P_,H_,k):.3f}, final vs pretrained {vs(F,P_,k):.3f}")
