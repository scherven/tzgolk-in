"""How the value of KINDS of drafts moved with the play net: play PPO self-play games on decks0, by the drafter of each deck."""
import sys,collections; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
from data import *
key=lambda d:tuple(sorted(d)); dr={}
f=S+"decks0-drafter.json"
if not os.path.exists(f):
    for p in sorted(glob.glob(D+"scorer/gen-a-mac/b*/")):
        if not os.path.exists(p+"done"): continue
        for l,q in zip(open(p+"decks.jsonl"),open(p+"pools.jsonl")): dr[key(json.loads(l)["deck"])]=json.loads(q)["drafter"].replace("\\","/").split("/")[-1]
    lab=[dr.get(key(json.loads(l)["deck"]),"?") for l in open(D+"bridge/decks0.jsonl")]; json.dump(lab,open(f,"w"))
lab=np.array(json.load(open(f))); print(collections.Counter(lab).most_common())
G=np.load(S+"ppo_games.npy",mmap_mode="r"); it=np.asarray(G[:,0]); ok=(G[:,3]+G[:,4]==0)&(G[:,5]>=0); G=np.asarray(G[ok]); it=G[:,0]; a,b,y=G[:,1],G[:,2],G[:,5].astype(float)
def cls(h,p): m=(lab[a]==h)&(lab[b]==p); q=(lab[a]==p)&(lab[b]==h); w=np.where(m,y,1-y); return m|q,w,np.where(m,a,b),np.where(m,b,a)
rng=np.random.default_rng(1)
def rate(sel,w,h): return w[sel].mean(),1.96*w[sel].std()/sel.sum()**.5
def boot(s1,s2,w,h):   # bootstrap over the heuristic decks: the same decks in both windows
    ids=np.unique(h[s1|s2]); pos=np.full(len(lab),-1); pos[ids]=np.arange(len(ids)); f=lambda s:(np.bincount(pos[h[s]],w[s],len(ids)),np.bincount(pos[h[s]],minlength=len(ids))); (x1,n1),(x2,n2)=f(s1),f(s2); o=[]
    for _ in range(2000): j=rng.integers(0,len(ids),len(ids)); o.append(x2[j].sum()/n2[j].sum()-x1[j].sum()/n1[j].sum())
    return np.percentile(o,[2.5,97.5])
for h,p,t in (("bot:heuristic","net.safetensors@1","heuristic drafts vs sampled pretrained drafts"),("bot:heuristic","net.safetensors","heuristic drafts vs argmax pretrained drafts"),("net.safetensors","net.safetensors@1","argmax vs sampled pretrained drafts")):
    m,w,hh,_=cls(h,p); print(f"\n{t}: {m.sum()} games")
    for lo,hi in ((0,50),(50,100),(100,200),(200,400),(400,600),(600,1000),(1000,1500),(1500,1966)):
        s=m&(it>=lo)&(it<hi); r=rate(s,w,hh); print(f"  i{lo}-{hi}: {r[0]:.4f} +-{r[1]:.4f} ({s.sum()})")
    s1,s2=m&(it<100),m&(it>=1000); d=w[s2].mean()-w[s1].mean(); lo,hi=boot(s1,s2,w,hh); print(f"  change i0-100 -> i1000-1966: {100*d:+.2f} points [{100*lo:+.2f}, {100*hi:+.2f}]")
