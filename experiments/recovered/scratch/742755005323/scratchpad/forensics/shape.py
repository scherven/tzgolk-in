"""Deck shape by drafter: cheap creatures, attackers, big blockers; and what the scorer pays for power and toughness."""
import json,glob,collections,numpy as np
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"
P=json.load(open(S+"pt.json"))
g=collections.defaultdict(list)
for c in ("c00","c01"):
    for b in sorted(glob.glob(D+f"bridge/gen/{c}/b*/done")):
        for l in open(b[:-4]+"pools.jsonl"): r=json.loads(l); g[(c,r["drafter"].replace("\\","/").split("/")[-1].replace(".safetensors",""))].append(r["deck"])
mi=np.load(S+"minority.npy"); cur=[json.loads(l)["deck"] for l in open(D+"runs/bridge/decks/current.jsonl")]
for c0 in (0,25600):
    for rep in (0,4):
        for b in (1,2):
            g["final"]+=[cur[c0+(rep+b)*3200+i] for i in range(3200) if not mi[i]]
sel=[("heuristic",g[("c00","bot:heuristic")]+g[("c01","bot:heuristic")]),("start (pretrained)",g[("c00","net")]),("after cycle 0",g[("c01","draft-c00")]),("final",g["final"])]
EV={"Flying","Menace","Trample"}
def st(d):
    c=[P[x] for x in d if x in P and P[x]["creature"]]; b=[(x["p"] or 0,x["t"] or 0) for x in c]; n=len(c)
    return [n,sum(x["mv"]<=2 for x in c),sum(x["mv"]<=3 for x in c),sum(x["mv"]>=5 for x in c),sum(t>=4 for p,t in b),sum(t>=4 and x["mv"]<=4 for (p,t),x in zip(b,c)),sum(t>p for p,t in b),sum(p>t for p,t in b),sum(p>=3 for p,t in b),sum(p for p,t in b),sum(t for p,t in b),sum(bool(EV&set(x["kw"])) for x in c),sum("Defender" in x["kw"] for x in c),sum(not P[x]["land"] and not P[x]["creature"] for x in d if x in P)]
lab=["creatures","creatures mv<=2","creatures mv<=3","creatures mv>=5","toughness 4+","toughness 4+ for 4 mana or less","toughness > power","power > toughness","power 3+","total power","total toughness","flying, menace or trample","defenders","other spells"]
T=[np.array([st(d) for d in v],float) for _,v in sel]; print(f"{'per deck, mean +-95%':34s}"+"".join(f"{n+' ('+str(len(v))+')':>28s}" for n,v in sel))
for j,l in enumerate(lab): print(f"{l:34s}"+"".join(f"{t[:,j].mean():20.2f} +-{1.96*t[:,j].std()/len(t)**.5:.2f}" for t in T))
print(f"{'power minus toughness per creature':34s}"+"".join(f"{((t[:,9]-t[:,10]).sum()/t[:,0].sum()):28.3f}" for t in T)); print(f"{'mean power / toughness':34s}"+"".join(f"{t[:,9].sum()/t[:,0].sum():20.2f} / {t[:,10].sum()/t[:,0].sum():.2f}" for t in T))
# what the scorer pays for a body: weighted regression of card weights on power, toughness, mana value, evasion (creatures only)
names=json.load(open(S+"names.json")); W=dict(np.load(S+"weights.npz")); X0=np.load(S+"X0.npy"); fr=X0[:,:len(names)].mean(0)
ix=[i for i,n in enumerate(names) if n in P and P[n]["creature"] and P[n]["p"] is not None and P[n]["t"] is not None and fr[i]>.02]; F=np.array([[1,P[names[i]]["p"],P[names[i]]["t"],P[names[i]]["mv"],bool(EV&set(P[names[i]]["kw"]))] for i in ix],float); w=fr[ix]
m17=json.load(open(D+"human/fdn-deck-model.json")); m17=m17.get("model",m17); W["17Lands model (yardstick)"]=np.array([m17["weights"].get(n,0.0) for n in names])
print(f"\nwhat one point is worth in the scorer (logits per card; {len(ix)} creatures, weighted by play; +-95% robust)"); print(f"{'fitted on games of':34s}{'power':>18s}{'toughness':>18s}{'one mana more':>18s}{'evasion':>18s}   power/toughness")
for k in ("PPO i1600-1800 (160k)","PPO i0-200 (160k)","gae08 argmax labels (160k)","judge gae08 (48k)","judge night1 (48k)","judge bot (48k)","17Lands model (yardstick)"):
    y=W[k][ix]; A=F.T@(F*w[:,None]); b=np.linalg.solve(A,F.T@(w*y)); r=y-F@b; V=np.linalg.inv(A)@((F*(w*r)[:,None]).T@(F*(w*r)[:,None]))@np.linalg.inv(A); se=np.sqrt(np.diag(V)); print(f"{k:34s}"+"".join(f"{b[j]:+10.3f} +-{1.96*se[j]:.3f}" for j in (1,2,3,4))+f"   {b[1]/b[2]:.2f}")
