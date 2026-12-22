"""Features and a fast ridge logistic regression (IRLS on X'WX, chunked)."""
import json, sys, glob
import numpy as np
REPO="/Users/simonchervenak/Documents/GitHub/tzgolk-in/"
D=REPO+"mtg/data.nosync/"
sys.path.insert(0,REPO+"mtg/tools")
import scorer_fit as sf
CARDS=json.loads(open(D+"human/fdn-cards.json").read())
def feats(decks):
    X,names,groups=sf.features([{"deck":d} for d in decks],CARDS)
    return X,names,groups
def fit(X,a,b,y,C=0.1,iters=12,chunk=40000,w0=None,pen=None):
    """P(a beats b) = sigma((x_a-x_b).w + c); ridge 1/C on w (sklearn's convention), none on c."""
    p=X.shape[1]; w=np.zeros(p+1) if w0 is None else w0.copy()
    lam=np.full(p+1,1.0/C); lam[-1]=1e-9
    prev=None
    for it in range(iters):
        H=np.zeros((p+1,p+1)); g=np.zeros(p+1); ll=0.0
        for i in range(0,len(y),chunk):
            Z=np.empty((min(chunk,len(y)-i),p+1),np.float32); Z[:,:p]=X[a[i:i+chunk]]-X[b[i:i+chunk]]; Z[:,p]=1
            eta=Z@w.astype(np.float32); eta=eta.astype(np.float64); q=1/(1+np.exp(-eta)); t=y[i:i+chunk]
            ll+=np.logaddexp(0,eta).sum()-(t*eta).sum()
            v=np.sqrt(q*(1-q)).astype(np.float32); Zv=Z*v[:,None]; H+=(Zv.T@Zv).astype(np.float64); g+=(Z.T@(t-q).astype(np.float32)).astype(np.float64)
        obj=ll+0.5*(lam*w*w).sum()
        step=np.linalg.solve(H+np.diag(lam),g-lam*w); w=w+step
        if np.abs(step).max()<1e-5: break
    return w
def score(X,a,b,y,w,scale=1.0):
    p=X.shape[1]; s=X@w[:p]; eta=scale*(s[a]-s[b])+w[p]
    ll=(np.logaddexp(0,eta)-y*eta); return np.log(2)-ll.mean(), ll
def auc(eta,y):
    o=np.argsort(eta,kind="stable"); r=np.empty(len(eta)); r[o]=np.arange(1,len(eta)+1); n1=y.sum(); n0=len(y)-n1
    return (r[y==1].sum()-n1*(n1+1)/2)/(n1*n0)
