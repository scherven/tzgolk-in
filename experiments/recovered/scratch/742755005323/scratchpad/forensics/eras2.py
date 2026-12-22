"""Early vs late play net on the same decks, pooled eras; plus gae08's argmax
label games (scorer/gen-a-mac) for the same decks."""
import numpy as np, json, glob
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"
G=np.load(S+"ppo_games.npy"); N=30000
G=G[(G[:,3]+G[:,4]==0)&(G[:,5]>=0)][:,[0,1,2,5]]
# label games of gen-a-mac whose decks are in decks0
key={}
for i,l in enumerate(open(D+"bridge/decks0.jsonl")): key.setdefault(l.strip(),i)
lab=[]; nd=ng=0
for b in sorted(glob.glob(D+"scorer/gen-a-mac/b*/done")):
    p=b[:-4]; idx=np.array([key.get(l.strip(),-1) for l in open(p+"decks.jsonl")]); nd+=len(idx)
    g=[json.loads(l) for l in open(p+"games.jsonl")]; ng+=len(g)
    m=np.array([(idx[x["a"]],idx[x["b"]],x["win_a"]) for x in g if x["win_a"]!=0.5]); lab.append(m)
lab=np.concatenate(lab)
print("gen-a-mac decks",nd,"games",ng,"games with at least one decks0 deck",int(((lab[:,0]>=0)|(lab[:,1]>=0)).sum()))
def stats(a,b,y):
    S_=np.zeros(N);n=np.zeros(N);q=np.zeros(N); y=y-y.mean()
    for c,sg in ((a,1),(b,-1)):
        m=c>=0; S_+=np.bincount(c[m].astype(int),sg*y[m],N); n+=np.bincount(c[m].astype(int),minlength=N); q+=np.bincount(c[m].astype(int),y[m]**2,N)
    return S_,n,q
sets={"gae08 argmax labels":stats(lab[:,0],lab[:,1],lab[:,2])}
for nm,lo,hi in (("i0-100",0,100),("i0-200",0,200),("i200-1000",200,1000),("i1000-1966",1000,1966),("i1500-1966",1500,1966)):
    g=G[(G[:,0]>=lo)&(G[:,0]<hi)]; sets[nm]=stats(g[:,1],g[:,2],g[:,3].astype(float))
names=list(sets)
def cov(w):
    K=len(names); C=np.zeros((K,K))
    for e in range(K):
        for f in range(e,K):
            A,B=sets[names[e]],sets[names[f]]
            C[e,f]=C[f,e]=(w*(A[0]**2-A[2])).sum()/(w*(A[1]**2-A[1])).sum() if e==f else (w*A[0]*B[0]).sum()/(w*A[1]*B[1]).sum()
    return C
C=cov(np.ones(N)); rng=np.random.default_rng(1)
B=np.array([cov(rng.multinomial(N,np.ones(N)/N).astype(float)) for _ in range(400)])
rho=lambda C: C/np.sqrt(np.outer(np.diag(C),np.diag(C)))
R=rho(C); Rb=np.array([rho(b) for b in B])
for i,n in enumerate(names):
    print(f"{n:22s} games/deck {sets[n][1].mean():6.1f}  SD of true strength {np.sqrt(C[i,i]):.4f} +-{1.96*np.sqrt(np.maximum(B[:,i,i],0)).std():.4f}")
for i in range(len(names)):
    for j in range(i+1,len(names)):
        if {names[i],names[j]}<={"i0-100","i0-200"} or {names[i],names[j]}<={"i1000-1966","i1500-1966"}: continue
        lo,hi=np.percentile(Rb[:,i,j],[2.5,97.5]); 
        d=C[i,i]+C[j,j]-2*C[i,j]; db=B[:,i,i]+B[:,j,j]-2*B[:,i,j]
        print(f"{names[i]:20s} vs {names[j]:12s} rho {R[i,j]:.3f} [{lo:.3f}, {hi:.3f}]   SD of the change in a deck's strength {np.sqrt(max(d,0)):.3f} [{np.sqrt(max(np.percentile(db,2.5),0)):.3f}, {np.sqrt(max(np.percentile(db,97.5),0)):.3f}]")
