"""Draft x play 2x2 on the same 1,000 rooms: cells, main effects and the interaction, bootstrap over rooms (paired)."""
import json,sys,numpy as np
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/bridge/"
def cell(p):
    w={}
    for l in open(p):
        r=json.loads(l); a=[s for s,x in enumerate(r["agents"]) if x.startswith("net:")]; assert a==[0]; k=n=0
        for m in r["matches"]:
            for g in m["games"]:
                if 0 in g["seats"] and g.get("winner") is not None: n+=1; k+=g["winner"]==0
        w[r["room"]]=(k,n,r["seed"])
    return w
P={"hs":cell(D+"final/pod-gae08.jsonl"),"he":cell(D+"final/pod-final-hd.jsonl"),"ds":cell(sys.argv[1]),"de":cell(D+"final/pod-joint.jsonl")}
R=sorted(set.intersection(*(set(v) for v in P.values()))); assert all(len({v[r][2] for v in P.values()})==1 for r in R); print(len(R),"rooms, same seeds in all four arms")
A={k:np.array([v[r][:2] for r in R],float) for k,v in P.items()}; lg=lambda p:np.log(p/(1-p))
def stats(ix):
    p={k:v[ix,0].sum()/v[ix,1].sum() for k,v in A.items()}
    return [p["hs"],p["he"],p["ds"],p["de"],p["he"]-p["hs"],p["de"]-p["ds"],p["ds"]-p["hs"],p["de"]-p["he"],p["de"]-p["ds"]-p["he"]+p["hs"],lg(p["he"])-lg(p["hs"]),lg(p["de"])-lg(p["ds"]),lg(p["ds"])-lg(p["hs"]),lg(p["de"])-lg(p["he"]),lg(p["de"])-lg(p["ds"])-lg(p["he"])+lg(p["hs"])]
rng=np.random.default_rng(0); n=len(R); s=np.array(stats(np.arange(n))); B=np.array([stats(rng.integers(0,n,n)) for _ in range(4000)]); lo,hi=np.percentile(B,[2.5,97.5],0)
for t,a,b,c in zip(["heuristic draft + start play","heuristic draft + final play","final drafter + start play","final drafter + final play","play gain, heuristic draft","play gain, final drafter","draft gain, start play","draft gain, final play","INTERACTION (win rate)","play gain, heuristic draft (logit)","play gain, final drafter (logit)","draft gain, start play (logit)","draft gain, final play (logit)","INTERACTION (logit)"],s,lo,hi): print(f"{t:36s} {a:+.4f} [{b:+.4f}, {c:+.4f}]")
print("games per arm",{k:int(v[:,1].sum()) for k,v in A.items()})
