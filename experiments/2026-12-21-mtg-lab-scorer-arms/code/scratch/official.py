import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
def model_s(X,names,path):
    m=json.loads(Path(path).read_text()); mm=m["model"]; nm=[str(x) for x in names if str(x) not in BASICS]
    by={g["feature"]:g["w"] for g in mm.get("shape",[])}
    w=[mm["weights"].get(n,0.0) for n in nm]+[mm["colors"].get(str(k),0.0) for k in range(6)]
    for f,u in SHAPE: w+=by.get(f,[0.0]*(len(u)+1))
    return X@np.array(w,np.float32), float(mm.get("intercept",0) or 0)
if __name__=="__main__":
    z=load(); X=base_features(z["deck"],z["names"]); G=z["games"]; who,batch,src=z["who"],z["batch"],z["src"]; N=len(who); T=["H","P","P1","D","D1"]
    B=REPO/"mtg/data.nosync/bridge"
    ds=DeckStats(G,who,batch,N)
    S={"17L":model_s(X,z["names"],REPO/"mtg/data.nosync/human/fdn-deck-model.json"),"s0":model_s(X,z["names"],B/"s0.json"),"s-c01":model_s(X,z["names"],B/"s-c01.json"),"s-current(c09)":model_s(X,z["names"],B/"s-current.json")}
    np.savez(D/"s_official.npz",**{k:v[0] for k,v in S.items()})
    for nm,(s,ic) in S.items():
        for sm,sn in ((2,"c01"),):
            for a,b in ((3,3),(3,4),(3,2),(3,0),(2,2)):
                g=G[(src[G[:,0]]==sm)]; ta,tb=who[g[:,0]],who[g[:,1]]; g=g[((ta==a)&(tb==b))|((ta==b)&(tb==a))]; g=g[g[:,2]!=1]
                d=s[g[:,0]]-s[g[:,1]]+ic; y=(g[:,2]//2).astype(float); q=gain(d,y); sl=np.polyfit(d,y-.5,1)[0]*4
                print(f"{nm:16s} {sn} {T[a]}-{T[b]} n {len(g):6d} gain {q.mean():.4f}+-{1.96*q.std()/len(q)**.5:.4f} auc {auc(d,y):.4f} slope {sl:.2f} rms edge {np.sqrt(np.mean((sig(d)-.5)**2)):.3f} acc {((d>0)==(y==1)).mean():.3f}")
            for t in (3,2):
                k=(src==sm)&(who==t); e,ci=ncorr(ds,s,k,batch*8+who); print(f"   {nm} {T[t]} r(S,true) {e[0]:.3f} [{ci[0,0]:.3f},{ci[1,0]:.3f}] sd(s) {e[3]**.5:.3f}")
