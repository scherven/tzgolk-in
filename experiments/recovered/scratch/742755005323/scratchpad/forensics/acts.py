"""Single attacks, single blocks, lands and casts per game from the logged action ids (no replay), over the play run."""
import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
import numpy as np; from gamelog import read
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-play/games/"; K=["land","cast","activate","target mine","target theirs","attack with one","block with one","select"]
R=[]
for k in range(0,1966,8):
    for deal,pol,tag,a,sc in read(D+f"i{k:05d}.bin.zst",actions=True):
        if any(pol): continue
        s=a[a>=64]; R.append([k,len(a)]+list(np.bincount((s-64)%8,minlength=8)))
R=np.array(R); print(len(R),"self-play games (current net on both sides), every 8th iteration; per game, +-95%"); print(f"{'':14s}{'decisions':>14s}"+"".join(f"{x:>18s}" for x in K))
for lo,hi in ((0,16),(16,100),(100,200),(200,400),(400,600),(600,1000),(1000,1400),(1400,1966)):
    r=R[(R[:,0]>=lo)&(R[:,0]<hi)][:,1:]; m=r.mean(0); e=1.96*r.std(0)/len(r)**.5; print(f"i{lo:4d}-{hi:4d}    {m[0]:7.1f} +-{e[0]:.1f}"+"".join(f"{m[j]:10.2f} +-{e[j]:.2f}" for j in range(1,9)))
