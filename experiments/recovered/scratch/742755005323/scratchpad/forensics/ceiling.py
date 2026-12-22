"""True deck-strength variance (noise removed) and the share of it an additive scorer explains, by drafter."""
import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
from data import *
names=json.load(open(S+"names.json")); W=dict(np.load(S+"weights.npz"))
def filew(p):
    m=json.loads(open(p).read())["model"]; w=[m["weights"].get(n,0.0) for n in names]+[m["colors"].get(str(k),0.0) for k in range(6)]
    by={g["feature"]:g["w"] for g in m.get("shape",[])}
    for f,u in lr.sf.SHAPE: w+=by.get(f,[0.0]*(len(u)+1))
    return np.array(w+[float(m.get("intercept") or 0)])
for n in ("s0","s-c01","s-current"): W["file "+n]=filew(D+f"bridge/{n}.json")
rng=np.random.default_rng(0)
def load(c,bs):
    X=[];A=[];B=[];Y=[];C=[];dr=[];off=0
    for b in bs:
        p=D+f"bridge/gen/{c}/b{b:05d}"; x,a,bb,y,_=batches([p]); d=[json.loads(l)["drafter"].replace("\\","/").split("/")[-1] for l in open(p+"/pools.jsonl")]
        X.append(x);A.append(a+off);B.append(bb+off);Y.append(y);dr+=[f"{q}" for q in d];C.append(np.full(len(x),b));off+=len(x)
    return np.concatenate(X),np.concatenate(A),np.concatenate(B),np.concatenate(Y),np.array(dr),np.concatenate(C)
def study(title,X,a,b,y,sel,batch,keys):
    n=np.zeros(len(X)); S1=np.zeros(len(X)); S2=np.zeros(len(X)); 
    m0=y.mean()   # first seat's edge
    r=y-m0
    for i,sg in ((a,1),(b,-1)): np.add.at(S1,i,sg*r); np.add.at(S2,i,r*r); np.add.at(n,i,1)
    ix=np.flatnonzero(sel&(n>1))
    # centre within batch (field strength differs by batch)
    mu=np.zeros(len(X))
    for k in np.unique(batch): q=ix[batch[ix]==k]; mu[q]=S1[q].sum()/n[q].sum()
    c1=S1-mu*n; num=c1**2-(S2-2*mu*S1+mu*mu*n); den=n*n-n
    V=num[ix].sum()/den[ix].sum(); bs=np.array([num[j].sum()/den[j].sum() for j in (rng.choice(ix,len(ix)) for _ in range(400))]); lo,hi=np.percentile(bs,[2.5,97.5])
    print(f"\n{title}: {len(ix)} decks, {int(n[ix].sum())} deck-games; true strength SD {np.sqrt(max(V,0)):.4f} [{np.sqrt(max(lo,0)):.4f}, {np.sqrt(max(hi,0)):.4f}] (win probability against the field)")
    for k in keys:
        s=X@W[k][:-1]; g=np.zeros(len(X))
        # predicted win probability against the batch's field
        for q in np.unique(batch): f=s[batch==q]; i=np.flatnonzero(sel&(batch==q)); g[i]=np.array([(1/(1+np.exp(-(v-f)))).mean() for v in s[i]]) if len(i)<20000 else 0; g[i]-=np.average(g[i],weights=n[i])
        w=n; cov=lambda j:(c1[j]*g[j]).sum()/n[j].sum(); var=lambda j:(n[j]*g[j]**2).sum()/n[j].sum()
        ex=lambda j,v:cov(j)**2/var(j)/v
        b2=np.array([ex(j,num[j].sum()/den[j].sum()) for j in (rng.choice(ix,len(ix)) for _ in range(300))])
        print(f"   {k:28s} SD of prediction {np.sqrt(var(ix)):.4f}  slope (truth per unit predicted) {cov(ix)/var(ix):.2f}  share of true variance explained {ex(ix,V):.2f} [{np.percentile(b2,2.5):.2f}, {np.percentile(b2,97.5):.2f}]")
K=["PPO i0-200 (160k)","PPO i1600-1800 (160k)","gae08 argmax labels (160k)","file s0","file s-c01","file s-current"]
X,a,b,y,dr,bt=load("c01",[1,2]); study("cycle-0 drafter's decks, played by i411 (c01 b1-2)",X,a,b,y,dr=="draft-c00.safetensors",bt,K)
X,a,b,y,dr,bt=load("c00",[1,2,5,6]); study("pretrained drafter (argmax), played by i24 (c00)",X,a,b,y,dr=="net.safetensors",bt,K[:4])
X,a,b,y,dr,bt=load("c00",[0,3,4,7]); study("pretrained drafter (T=1), played by i24 (c00)",X,a,b,y,dr=="net.safetensors@1",bt,K[:4])
