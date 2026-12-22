import os
os.environ.setdefault("VECLIB_MAXIMUM_THREADS","2"); os.environ.setdefault("OMP_NUM_THREADS","2")
import numpy as np, sys
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/bridge2-scorer/"
z=np.load(D+"labels.npz"); who,batch,src,G=z["who"],z["batch"],z["src"],z["games"]
names=[str(x) for x in z["drafters"]]
# pair type per batch
a,b,y2,bb=G.T; y=y2/2.
N=len(who)
print("games",len(G),"draws",(y2==1).mean(), "seat0 win",y.mean())
# per deck-game rows
i=np.concatenate([a,b]); o=np.concatenate([b,a]); r=np.concatenate([y,1-y]); seat=np.concatenate([np.zeros(len(a)),np.ones(len(b))]).astype(int)
bt=np.concatenate([bb,bb])
# center on (batch, type, seat) means, dropping draws? keep as 0.5
key=bt*10+who[i]*2+seat
m=np.bincount(key,r)/np.maximum(np.bincount(key),1)
res=r-m[key]
n=np.bincount(i,minlength=N); s1=np.bincount(i,res,minlength=N); s2=np.bincount(i,res**2,minlength=N)
num=s1**2-s2; den=n*(n-1)
grp=np.arange(N)//8  # pod
def var(mask):
    g=grp[mask]; ug,inv=np.unique(g,return_inverse=True)
    A=np.bincount(inv,num[mask]); B=np.bincount(inv,den[mask]); T=A.sum()/B.sum()
    # delta method over pods
    e=(A-T*B)/B.mean(); se=e.std(ddof=1)/np.sqrt(len(ug))
    return T,se
for s in range(3):
    for t in range(5):
        k=(src==s)&(who==t)
        if k.sum()<100: continue
        T,se=var(k)
        print(["gen-a","c00","c01"][s],names[t],"decks",k.sum(),"games/deck %.2f"%n[k].mean(),"win vs field %.3f"%(np.bincount(i,r,minlength=N)[k].sum()/n[k].sum()),"Var(p)=%.5f +- %.5f  SD(p)=%.4f"%(T,1.96*se,np.sqrt(max(T,0))))
