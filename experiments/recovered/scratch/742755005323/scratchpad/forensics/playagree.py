"""Where did the play net change? The nets of the run on the same stored decisions (c08 self-play, chunk c000, shards s00-s02)."""
import sys, json, numpy as np, torch
from pathlib import Path
sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train")
import shards, model as M
from safetensors.torch import load_file
torch.set_num_threads(2)
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"; R=D+"runs/bridge-play/"
spec=json.load(open(R+"spec.json")); ent=np.fromfile(R+"entities.f32",np.float32).reshape(spec["entity"]["n_rows"],-1); KIND=spec["kind_names"]
B=[shards.load_shard(Path(D+f"lab/sp-c08/c000/s{k:02d}"),spec) for k in range(3)]
def lg(net,b):
    n=len(b["act"]); L=int(b["nlegal"].max()); off=np.r_[0,np.cumsum(b["nlegal"])]
    row=np.repeat(np.arange(n),b["nlegal"]); col=np.arange(len(row))-off[row]; ids=np.zeros((n,L),np.int64); ids[row,col]=b["legal"]; mask=np.zeros((n,L),bool); mask[row,col]=True
    sr=np.repeat(np.arange(n),b["nsp"])
    with torch.no_grad():
        z=net.trunk(torch.tensor(b["obs"]),(torch.tensor(b["sp"]),torch.tensor(sr)))
        l=net.policy_logits(z,torch.tensor(ids),torch.tensor(mask),(torch.tensor(b["afeat"]),torch.tensor(row),torch.tensor(col)))
    return torch.log_softmax(l,1).numpy()[row,col]          # flat, one per legal action
nl=np.concatenate([b["nlegal"] for b in B]); N=len(nl); off=np.r_[0,np.cumsum(nl)]; dec=np.repeat(np.arange(N),nl); kind=np.concatenate([b["kind"] for b in B]); af=np.concatenate([b["afeat"] for b in B]); act=np.concatenate([b["act"] for b in B]); logp=np.concatenate([b["logp"] for b in B])
game=np.concatenate([b["game"]+10**6*k for k,b in enumerate(B)]); _,game=np.unique(game,return_inverse=True); ng=game.max()+1
its=[0,100,400,1000,1500,1960]; P={}
for i in its:
    net=M.Net(spec,256,6,128,True); mi=net.load_state_dict(load_file(R+f"nets/i{i:05d}.safetensors"),strict=False); assert not mi.unexpected_keys; net.set_entities(ent); net.eval(); P[i]=np.concatenate([lg(net,b) for b in B])
print("parity with the logged log-probs (i1960): max |diff|",np.abs(P[1960][off[:-1]+act]-logp).max(),"decisions",N,"games",ng)
sm=lambda x:np.add.reduceat(x,off[:-1])
def top(p): m=np.maximum.reduceat(p,off[:-1]); h=np.flatnonzero(p==m[dec]); o=np.full(N,-1); o[dec[h][::-1]]=(h-off[dec[h]])[::-1]; return o
T={i:top(P[i]) for i in its}; kl=lambda a,b:sm(np.exp(P[a])*(P[a]-P[b])); ent_=lambda a:-sm(np.exp(P[a])*P[a])
def ci(v,m): g=game[m]; r=np.bincount(g,v[m]-v[m].mean(),ng); return v[m].mean(),1.96*np.sqrt((r**2).sum())/m.sum()
print("\nshare of decisions with the same top choice as the final net (i1960), and KL(final || net) in nats, by kind")
print(f"{'kind':10s}{'decisions':>10s}"+"".join(f"{'i'+str(i):>22s}" for i in its[:-1]))
for k in [None]+list(range(5)):
    m=np.ones(N,bool) if k is None else kind==k
    if m.sum()<50: continue
    print(f"{'all' if k is None else KIND[k]:10s}{m.sum():10d}"+"".join("   %.3f / %.3f      "%(ci((T[i]==T[1960]).astype(float),m)[0],ci(kl(1960,i),m)[0]) for i in its[:-1]))
tot=kl(1960,0).sum(); print("share of the total KL(final||start) by kind:",{KIND[k]:round(float(kl(1960,0)[kind==k].sum()/tot),3) for k in range(5)})
na=af[:,57].astype(int); nb=af[:,59].astype(int); ma=np.maximum.reduceat(na,off[:-1]); atk=kind==1; blk=kind==2
print("\nprobability each net gives, on the same decisions, +-95% over games")
print(f"{'':44s}"+"".join(f"{'i'+str(i):>18s}" for i in its))
rows=[("attack, 2+ possible: everybody",atk&(ma>=2),lambda p:sm(np.exp(p)*(na==ma[dec]))),("attack, 3+ possible: everybody",atk&(ma>=3),lambda p:sm(np.exp(p)*(na==ma[dec]))),("attack, 2+ possible: nobody",atk&(ma>=2),lambda p:sm(np.exp(p)*(na==0))),("attack, 1 possible: attack",atk&(ma==1),lambda p:sm(np.exp(p)*(na==1))),("block: at least one blocker",blk,lambda p:sm(np.exp(p)*(nb>0)))]
for t,m,f in rows: print(f"{t+' ('+str(m.sum())+')':44s}"+"".join("%9.3f +-%.3f  "%ci(f(P[i]),m) for i in its))
v0,v1=rows[0][2](P[0]),rows[0][2](P[1960]); m=rows[0][1]; print("change start->final, everybody with 2+ possible: %+.3f +-%.3f"%ci(v1-v0,m)); f=rows[4][2]; print("change start->final, blocks at least once: %+.3f +-%.3f"%ci(f(P[1960])-f(P[0]),blk))
