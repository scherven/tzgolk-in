import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
import time
z=load(); X=base_features(z["deck"],z["names"]); G=z["games"]; who,batch,src=z["who"],z["batch"],z["src"]; N=len(who)
T=["H","P","P1","D","D1"]
ds=DeckStats(G,who,batch,N)
t0=time.time()
# additive model, 4-fold by batch on gen-a + c00; predictions out of fold. c01 predicted by the model trained on all gen-a + c00.
s=np.zeros(N); icpt=np.zeros(N)
old=batch<80
for f in range(4):
    te=old&(batch%4==f); tr=old&~te
    Gt=G[tr[G[:,0]]]; w,c=fit_bt(X,Gt,C=0.1); s[te]=X[te]@w; icpt[te]=c; print("fold",f,len(Gt),"%.0fs"%(time.time()-t0),flush=True)
w,c=fit_bt(X,G[old[G[:,0]]],C=0.1); s[~old]=X[~old]@w; icpt[~old]=c
np.savez(D/"s_additive_oof.npz",s=s,icpt=icpt,w=w,c=c)
def rep(name,mask_g):
    g=G[mask_g]; g=g[g[:,2]!=1]; y=(g[:,2]//2).astype(float); d=s[g[:,0]]-s[g[:,1]]+icpt[g[:,0]]
    q=gain(d,y); print(f"{name:28s} games {len(g):7d} gain {q.mean():.4f} +-{1.96*q.std()/len(q)**.5:.4f} auc {auc(d,y):.4f} sd(d) {d.std():.3f} acc {((d>0)==(y==1)).mean():.4f}")
for sname,sm in (("gen-a",0),("c00",1),("c01",2)):
    ga=src[G[:,0]]==sm; ta,tb=who[G[:,0]],who[G[:,1]]
    rep(sname+" all",ga)
    for p in range(5):
        for q in range(p,5):
            m=ga&(((ta==p)&(tb==q))|((ta==q)&(tb==p)))
            if m.sum()>1500: rep(f"  {sname} {T[p]}-{T[q]}",m)
print()
for sname,sm in (("gen-a",0),("c00",1),("c01",2)):
    for t in range(5):
        k=(src==sm)&(who==t)
        if k.sum()<300: continue
        e,ci=ncorr(ds,s,k,batch*8+who)
        print(f"{sname:6s}{T[t]:3s} decks {k.sum():6d}  r(S,true) {e[0]:.3f} [{ci[0,0]:.3f},{ci[1,0]:.3f}]  share r2 {e[0]**2:.2f}  V {e[1]:.5f} [{ci[0,1]:.5f},{ci[1,1]:.5f}] sd(s) {e[3]**.5:.3f} slope p/s {e[2]:.3f} [{ci[0,2]:.3f},{ci[1,2]:.3f}]")
