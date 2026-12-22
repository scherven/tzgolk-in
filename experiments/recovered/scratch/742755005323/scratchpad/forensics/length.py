import json,re,numpy as np
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; L=[json.loads(l) for l in open("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/queue/cpu/050-forensics-length.log") if l.startswith("{")]
print(len(L),"games; errors",sum("error" in x for x in L)); R=[]
for x in L:
    g=x.get("game")
    if not g or g.get("winner") is None: continue
    R.append([x["i"],any(x["policies"]),g["turns"],sum(g["attackers"]),sum(g["blockers"]),sum(g["block_choices"]),sum(g["no_blocks"]),g["life"][1-g["winner"]],g["life"][g["winner"]]])
R=np.array(R,float); R=R[R[:,1]==0]; print(f"{'iterations':>14s} games   turns  attackers/turn  blockers/turn  no-block share  loser's life  winner's life")
for lo,hi in ((0,200),(200,600),(600,1000),(1000,1500),(1500,1966),(0,983),(983,1966)):
    r=R[(R[:,0]>=lo)&(R[:,0]<hi)]; f=lambda a:f"{a.mean():.2f} +-{1.96*a.std()/len(a)**.5:.2f}"; q=lambda n,d:(lambda p,e:f"{p:.3f} +-{1.96*e:.3f}")(n.sum()/d.sum(),np.sqrt(((n-n.sum()/d.sum()*d)**2).sum())/d.sum())
    print(f"i{lo:5d}-{hi:5d} {len(r):6d}  {f(r[:,2])}  {q(r[:,3],r[:,2])}  {q(r[:,4],r[:,2])}  {q(r[:,6],r[:,5])}  {f(r[:,7])}  {f(r[:,8])}")
