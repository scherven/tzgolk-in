import numpy as np, json, sys, glob
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in"
d=f"{R}/mtg/data.nosync/lab/sp-c08/c000/s00/"
u16=lambda n: np.fromfile(d+n,np.uint16); i8=lambda n: np.fromfile(d+n,np.int8)
nl=u16("nlegal.u16"); n=len(nl); kind=np.fromfile(d+"kind.u8",np.uint8)
lib=u16("oracle.lib.u16").reshape(n,2,12); tn=u16("tok.n.u16"); tid=u16("tok.id.u16"); tf=i8("tok.f.i8").reshape(-1,26); act=i8("tok.act.i8").reshape(-1,2); npair=np.fromfile(d+"tok.npair.u8",np.uint8); pair=i8("tok.pair.i8").reshape(-1,2)
assert tn.sum()==len(tid)==len(tf) and nl.sum()==len(act)==len(npair) and npair.sum()==len(pair)
names=None
import re
v=json.load(open(f"{R}/mtg/data.nosync/lab/sp-c08/spec.json"))
print([k for k in v][:30])
leg=u16("legal.u16"); lo=np.r_[0,np.cumsum(nl)]; to=np.r_[0,np.cumsum(tn)]; po=np.r_[0,np.cumsum(npair)]
Z=["hand","bf","gy","exile","stack"]
sys.path.insert(0,R+"/mtg/tools"); import departures
voc=departures.vocab(v)
nm=lambda i: voc[i] if i<len(voc) else str(i)
seen=0
for k in range(300,n):
    if kind[k]!=2 and seen%2==0 or kind[k]!=1 and seen%2==1: continue
    if nl[k]<3: continue
    seen+=1
    print(f"--- record {k} kind {kind[k]} legal {nl[k]}  my next cards {[nm(x) for x in lib[k,0,:3]]}  opp next {[nm(x) for x in lib[k,1,:3]]}")
    for j in range(to[k],to[k+1]):
        f=tf[j]
        if Z[f[0]]=="gy": continue
        print(f"   {j-to[k]:2d} {Z[f[0]]:5s} {'me ' if f[1] else 'opp'} {nm(tid[j]):28s} {f[5]}/{f[6]} dmg {f[7]} {'T' if f[3] else ' '}{'S' if f[4] else ' '}{'A' if f[12] else ' '}{'B' if f[14] else ' '}{'tok' if f[15] else ''} att {f[17]} blk {f[18]} types {f[19]:07b} kw {f[20]:07b} {f[21]:07b} mv {f[22]} stack {f[24]} can {f[25]}")
    for j in range(lo[k],min(lo[k+1],lo[k]+8)):
        print(f"     action {leg[j]} about {act[j,0]} target {act[j,1]} pairs {pair[po[j]:po[j+1]].tolist()}")
    if seen>=3: break
import collections
print("zones", collections.Counter(tf[:,0].tolist()), "tokens per record", tn.mean(), tn.max())
print("actions with token", (act[:,0]>=0).mean(), "target != -1", (act[:,1]!=-1).mean())
for kd in range(5):
    m=np.repeat(kind,nl)==kd
    if m.any(): print("kind",kd,"actions",m.sum(),"about a token",round((act[m,0]>=0).mean(),3),"has target",round((act[m,1]!=-1).mean(),3),"pairs/action",round(npair[m].mean(),2))
