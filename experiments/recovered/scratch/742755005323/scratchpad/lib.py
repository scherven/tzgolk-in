import os
os.environ.setdefault("VECLIB_MAXIMUM_THREADS","2"); os.environ.setdefault("OMP_NUM_THREADS","2")
import numpy as np, json, sys
from pathlib import Path
REPO=Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
D=REPO/"mtg/data.nosync/lab/bridge2-scorer"
sys.path.insert(0,str(REPO/"mtg/tools")); sys.path.insert(0,str(REPO/"mtg/train"))
BASICS=("Plains","Island","Swamp","Mountain","Forest")
SHAPE=[("creatures",[9,11,13,15,17]),("cheap",[3,5,7,9]),("expensive",[0,2,4,6]),("lands",[15,16,17])]
CARDS=json.loads((REPO/"mtg/data.nosync/human/fdn-cards.json").read_text())

def load():
    z=np.load(D/"labels.npz")
    return {k:z[k] for k in z.files}

def base_features(deck,names):
    """the current scorer's features: card counts, colour count one-hot, shape bins."""
    names=[str(x) for x in names]
    nb=[i for i,c in enumerate(names) if c not in BASICS]
    land=np.array([CARDS[c]["land"] for c in names]); cre=np.array([bool(CARDS[c]["creature"]) and not CARDS[c]["land"] for c in names])
    mv=np.array([CARDS[c].get("mv",0) for c in names]); col=np.array([CARDS[c]["colors"] for c in names])
    d=deck.astype(np.float32)
    nonl=~land
    cnt={"creatures":d[:,cre].sum(1),"cheap":d[:,nonl&(mv<=2)].sum(1),"expensive":d[:,nonl&(mv>=5)].sum(1),"lands":d[:,land].sum(1)}
    ncol=np.zeros(len(d),int)
    for k in range(5):
        c=nonl&((col>>k)&1==1)
        ncol+=(d[:,c].sum(1)>0)
    parts=[d[:,nb],np.eye(6,dtype=np.float32)[np.minimum(ncol,5)]]
    for f,u in SHAPE:
        parts.append(np.eye(len(u)+1,dtype=np.float32)[np.searchsorted(u,cnt[f],side="left")])
    return np.concatenate(parts,1)

def fit_bt(X,G,C=0.1,iters=8,w=None,chunk=200000,prior=None):
    """L2 logistic regression on X[a]-X[b] + intercept (unpenalised-ish). G rows (a,b,y2,...). Newton. C as sklearn's (penalty 1/(2C)|w|^2)."""
    G=G[G[:,2]!=1]; y=(G[:,2]//2).astype(np.float64)
    k=X.shape[1]; th=np.zeros(k+1) if prior is None else np.append(prior[0],prior[1]).astype(float)
    th0=th.copy() if prior is not None else np.zeros(k+1)
    R=np.full(k+1,1.0/C); R[-1]=1e-6
    for it in range(iters):
        g=R*(th-th0); H=np.diag(R)
        for c in range(0,len(G),chunk):
            s=slice(c,c+chunk); x=(X[G[s,0]]-X[G[s,1]]).astype(np.float32); x=np.concatenate([x,np.ones((len(x),1),np.float32)],1)
            p=1/(1+np.exp(-(x@th.astype(np.float32)))).astype(np.float64)
            ww=np.ones(len(p)) if w is None else w[s]
            g+=x.T@((p-y[s])*ww).astype(np.float32)
            q=np.sqrt(p*(1-p)*ww).astype(np.float32)[:,None]; xx=x*q
            H+=(xx.T@xx).astype(np.float64)
        d=np.linalg.solve(H,g); th-=d
        if np.abs(d).max()<1e-5: break
    return th[:-1],th[-1]

def gain(d,y):
    """log-loss gain over a coin, nats; d = logit"""
    return np.log(2)-np.logaddexp(0,-(2*y-1)*d)

def auc(s,y):
    o=np.argsort(s,kind="mergesort"); s=s[o]; y=y[o]
    # average ranks
    r=np.empty(len(s)); 
    u,inv,c=np.unique(s,return_inverse=True,return_counts=True); cs=np.cumsum(c); r=(cs-(c-1)/2.)[inv]
    n1=y.sum(); n0=len(y)-n1
    return (r[y==1].sum()-n1*(n1+1)/2)/(n1*n0)

class DeckStats:
    """per-deck sums for moment estimators. Residuals centred on batch x type x seat."""
    def __init__(s,G,who,batch,N):
        a,b,y2,bb=G.T; y=y2/2.
        s.i=np.concatenate([a,b]); s.r=np.concatenate([y,1-y]); seat=np.concatenate([np.zeros(len(a)),np.ones(len(b))]).astype(int)
        bt=np.concatenate([bb,bb]); key=(bt.astype(np.int64)*8+who[s.i])*2+seat
        m=np.bincount(key,s.r)/np.maximum(np.bincount(key),1); s.res=s.r-m[key]
        s.n=np.bincount(s.i,minlength=N).astype(float); s.s1=np.bincount(s.i,s.res,minlength=N); s.s2=np.bincount(s.i,s.res**2,minlength=N)
        s.num=s.s1**2-s.s2; s.den=s.n*(s.n-1); s.grp=np.arange(N)//8; s.win=np.bincount(s.i,s.r,minlength=N)

def ratio(A,B,g):
    ug,inv=np.unique(g,return_inverse=True); A=np.bincount(inv,A); B=np.bincount(inv,B); T=A.sum()/B.sum(); e=(A-T*B)/B.mean()
    return T,e.std(ddof=1)/np.sqrt(len(ug))

def ncorr(ds,s,mask,center,B=400,seed=0):
    """noise-corrected correlation of deck score s with the true field win prob: cov(s,res)/sqrt(var s * V). center: group ids for centring s.
    returns r, (lo,hi), V, slope(p per unit s)"""
    k=np.flatnonzero(mask&(ds.n>0)); c=center[k]; u,inv=np.unique(c,return_inverse=True)
    sm=np.bincount(inv,s[k])/np.bincount(inv); sc=s[k]-sm[inv]
    g=ds.grp[k]; ug,gi=np.unique(g,return_inverse=True); m=len(ug)
    # per pod sums
    q=np.stack([np.bincount(gi,x) for x in (sc*ds.s1[k],ds.n[k],sc*sc,np.ones(len(k)),ds.num[k],ds.den[k],sc*sc*ds.n[k])],1)
    def f(t):
        cov=t[0]/t[1]; vs=t[2]/t[3]; V=t[4]/t[5]
        return cov/np.sqrt(max(vs,1e-12)*max(V,1e-9)),V,cov/vs,vs
    est=f(q.sum(0)); rng=np.random.default_rng(seed); bs=np.array([f(q[rng.integers(0,m,m)].sum(0)) for _ in range(B)])
    return est,np.percentile(bs,[2.5,97.5],axis=0)
