import numpy as np
from safetensors import safe_open
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-draft/nets/"
its=list(range(400,960,20)); T={}
for k in ("act_q.weight","act_q.bias","act1.weight","act1.bias","act2.weight","act2.bias"):
    T[k]=np.stack([safe_open(R+f"i{i:05d}.safetensors","np").get_tensor(k).astype(np.float64).ravel() for i in its])
print("tensor        size   |w| at 400 / 640 / 940    |step| per 20 its before/after i652   cos(step, next-but-one step) before / after")
for k,M in T.items():
    d=np.diff(M,axis=0); n=np.linalg.norm(d,axis=1); g=d@d.T/np.outer(n,n); a=[i for i in range(len(d)) if its[i+1]<=640]; b=[i for i in range(len(d)) if its[i]>=660]
    c=lambda q:np.mean([g[i,j] for i in q for j in q if j-i>=2]); print(f"{k:12s} {M.shape[1]:6d}   {np.linalg.norm(M[0]):6.2f} {np.linalg.norm(M[its.index(640)]):6.2f} {np.linalg.norm(M[-1]):6.2f}      {n[a].mean():.3f} / {n[b].mean():.3f}       {c(a):+.3f} / {c(b):+.3f}")
# which rows / columns carry the drift of act1.weight (128 x 44)?
for k,sh in (("act1.weight",(128,44)),("act2.weight",(128,128)),("act_q.weight",(128,256))):
    A=(T[k][its.index(640)]-T[k][0]).reshape(sh); e=(A**2); print(k,"i400->i640: share of squared change in the top 3 columns",np.sort(e.sum(0))[::-1][:3].sum()/e.sum(),"columns",np.argsort(-e.sum(0))[:5],"| top 5 rows",np.round(np.sort(e.sum(1))[::-1][:5].sum()/e.sum(),2))
    B=(T[k][-1]-T[k][its.index(660)]).reshape(sh)**2; print("       i660->i940:                                             ",np.sort(B.sum(0))[::-1][:3].sum()/B.sum(),"columns",np.argsort(-B.sum(0))[:5])
