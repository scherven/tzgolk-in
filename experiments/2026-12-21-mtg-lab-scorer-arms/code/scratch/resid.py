import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
z=load(); G=z["games"]; who,batch,src=z["who"],z["batch"],z["src"]; N=len(who); T=["H","P","P1","D","D1"]
q=np.load(D/"s_additive_oof.npz"); s,ic=q["s"],q["icpt"]
ds=DeckStats(G,who,batch,N)
d=s[G[:,0]]-s[G[:,1]]+ic[G[:,0]]; p=sig(d); y=G[:,2]/2.
def ustat(res_a,res_b):
    r=np.concatenate([res_a,res_b]); i=np.concatenate([G[:,0],G[:,1]])
    s1=np.bincount(i,r,minlength=N); s2=np.bincount(i,r*r,minlength=N); return s1**2-s2
e=y-p; 
# centre residuals per batch x type x seat
i=np.concatenate([G[:,0],G[:,1]]); r=np.concatenate([e,-e]); key=(np.concatenate([G[:,3],G[:,3]]).astype(np.int64)*8+who[i])*2+np.r_[np.zeros(len(G)),np.ones(len(G))].astype(int)
m=np.bincount(key,r)/np.maximum(np.bincount(key),1); r=r-m[key]
s1=np.bincount(i,r,minlength=N); s2=np.bincount(i,r*r,minlength=N); num=s1**2-s2
print("type            decks   V total              V left after S (sd)                 gain S (same type)  ceiling gain [lo,hi]  share")
for sm,sn in ((0,"gen-a"),(1,"c00"),(2,"c01")):
    for t in range(5):
        k=(src==sm)&(who==t)
        if k.sum()<300: continue
        V,se=ratio(ds.num[k],ds.den[k],ds.grp[k]); Vr,ser=ratio(num[k],ds.den[k],ds.grp[k])
        g=G[(src[G[:,0]]==sm)&(who[G[:,0]]==t)&(who[G[:,1]]==t)]; g=g[g[:,2]!=1]
        dd=s[g[:,0]]-s[g[:,1]]+ic[g[:,0]]; gs=gain(dd,(g[:,2]//2).astype(float))
        c=[ceiling(sigma_of(max(v,1e-7))*2**.5)[0] for v in (V,V-1.96*se,V+1.96*se)]
        print(f"{sn:6s} {T[t]:3s} {k.sum():7d}  {V:.5f}+-{1.96*se:.5f}   {Vr:.5f}+-{1.96*ser:.5f} (sd {max(Vr,0)**.5:.4f}, 95% max {max(Vr+1.96*ser,0)**.5:.4f})   {gs.mean():.4f}+-{1.96*gs.std()/max(len(gs),1)**.5:.4f} (n {len(g)})   {c[0]:.4f} [{c[1]:.4f},{c[2]:.4f}]   S+4Vr {gs.mean()+4*max(Vr,0):.4f}  share {gs.mean()/(gs.mean()+4*max(Vr,1e-9)):.2f}")
