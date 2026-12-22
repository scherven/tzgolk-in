"""Gram matrices of (theta_k - theta_0) per layer group, for every 10th iteration."""
import sys, glob, os, numpy as np, time
from safetensors import safe_open
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/"
def group(k):
    if k.startswith(("ent1","ent_out","ent_ctx","ent_act")): return "card table (ent)"
    if k.startswith("sparse"): return "card ids (sparse)"
    if k.startswith("stem"): return "stem"
    if k.startswith(("blocks","ln_f")): return "trunk"
    if k.startswith("policy"): return "policy ids"
    if k.startswith("act"): return "policy features"
    return "value"
for run in sys.argv[1:]:
    fs=[f for f in sorted(glob.glob(R+run+"/nets/i*.safetensors")) if int(f[-17:-12])%10==0]
    its=np.array([int(f[-17:-12]) for f in fs]); assert (np.diff(its)==10).all(),its[:5]
    h=[safe_open(f,"np") for f in fs]; G={}; n0={}
    t=time.time()
    for k in h[0].keys():
        g=group(k); sh=h[0].get_slice(k).get_shape()
        rows=sh[0]; per=int(np.prod(sh[1:])) if len(sh)>1 else 1; step=max(1,int(150000//per))
        for r in range(0,rows,step):
            M=np.stack([x.get_slice(k)[r:min(r+step,rows)].astype(np.float32).ravel() for x in h])
            n0[g]=n0.get(g,0)+float((M[0].astype(np.float64)**2).sum()); M-=M[0].copy()
            G[g]=G.get(g,0)+(M@M.T).astype(np.float64)
    np.savez(S+f"gram-{run}.npz",its=its,groups=np.array(list(G)),G=np.stack([G[g] for g in G]),n0=np.array([n0[g] for g in G]))
    print(run,len(fs),"checkpoints",round(time.time()-t),"s",{g:round(np.sqrt(n0[g]),1) for g in G},flush=True)
