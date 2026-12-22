import json, sys, numpy as np
from pathlib import Path
R=Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in"); sys.path.insert(0,str(R/"mtg/tools"))
from scorer_gen import full
L=R/"mtg/data.nosync/lab/bridge2-scorer/deep"
cards=json.loads((R/"mtg/data.nosync/human/fdn-cards.json").read_text())
rows=[]; seen=set()
for f,pol in (("d1.stats","D1"),("d0.stats","D")):
    k={}
    for l in open(L/f):
        j=json.loads(l); deal=j["deal"]
        rep=k.get(deal,0); k[deal]=rep+1
        if pol=="D" and rep>0: continue
        for s,seat in enumerate(j["game"]["seats"]):
            rows.append({"i":len(rows),"pol":pol,"deal":deal,"seat":s,"rep":rep,"picks":seat["picks"],"deck":full(seat["deck"],cards),"score":seat["score"],"colors":seat["colors"]})
    print(f,len(k),"deals",set(k.values()))
(L/"pools.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
(L/"decks.jsonl").write_text("".join(json.dumps({"deck":r["deck"]})+"\n" for r in rows))
s=np.array([r["score"] for r in rows]); p=np.array([r["pol"] for r in rows]); cell=np.array([hash((r["deal"],r["seat"])) for r in rows])
print(len(rows),"decks; S* mean D1 %.4f D %.4f sd D1 %.4f D %.4f"%(s[p=="D1"].mean(),s[p=="D"].mean(),s[p=="D1"].std(),s[p=="D"].std()))
m=p=="D1"; u,inv=np.unique(cell[m],return_inverse=True); x=s[m]; mu=np.bincount(inv,x)/np.bincount(inv); w=((x-mu[inv])**2).sum()/(len(x)-len(u)); print("S* within-cell sd %.4f, between sd %.4f"%(w**.5,(x.var()-w*(1-1/8))**.5 if x.var()>w else 0), "cells",len(u))
# sharpened net: logits x50, so collect's temperature-1 sampling is argmax play
from safetensors import safe_open
from safetensors.numpy import save_file
src=R/"mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors"
with safe_open(src,"np") as f: meta=f.metadata(); sd={k:f.get_tensor(k) for k in f.keys()}
print({k:v.shape for k,v in sd.items() if "policy" in k or "act_q" in k}, meta)
for k in ("policy.weight","policy.bias","act_q.weight","act_q.bias"): sd[k]=(sd[k]*50).astype(np.float32)
save_file(sd,str(L/"c08-argmax.safetensors"),metadata=meta)
