"""Same decks, three players (heuristic bot, night1, gae08): noise-free
correlation of deck strength. The three judges replayed the same deals (same
seed), so for cross-judge covariances only games of DIFFERENT deals are
paired: C(e,f) = [sum_d S_e S_f - sum over shared deals]/[pairs]."""
import json, numpy as np, hashlib
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/mac-program/judge/"
arms=["bot-heuristic","17l-sims8","17l-sims32","17l-sims128"]; J=["bot","night1","gae08"]
M={}  # judge -> list of (deckkey a, b, y, dealkey)
decks={}; 
for arm in arms:
    fs=[open(D+f"{j}/{arm}/decks.jsonl").read() for j in J]
    print(arm,"same deck file under the three judges:",len({hashlib.md5(f.encode()).hexdigest() for f in fs})==1)
    n=len(fs[0].splitlines())
    for j in J:
        for l in open(D+f"{j}/{arm}/results.jsonl"):
            r=json.loads(l)
            if r["a_seat"]!=0: continue
            s0,s1=r["scores"]
            x=r["deal"]%n; y=(x+1+(r["deal"]//n)%(n-1))%n
            M.setdefault(j,{})[(arm,r["deal"])]=((arm,x),(arm,y),1.0 if s0>s1 else 0.0 if s1>s0 else None)
ids={}
def did(k): return ids.setdefault(k,len(ids))
T={}
for j in J:
    T[j]={k:(did(v[0]),did(v[1]),v[2]) for k,v in M[j].items() if v[2] is not None}
N=len(ids); print("decks",N,"games",{j:len(T[j]) for j in J})
isarm=np.zeros(N,int); armid=np.zeros(N,int)
for (arm,x),i in ids.items(): isarm[i]=(x%2==0); armid[i]=arms.index(arm)
def resid(j,demean=True):
    m=np.mean([v[2] for v in T[j].values()]); return {k:(a,b,y-m) for k,(a,b,y) in T[j].items()}
R={j:resid(j) for j in J}
def acc(j):
    S=np.zeros(N);n=np.zeros(N);q=np.zeros(N)
    for a,b,y in R[j].values(): S[a]+=y;S[b]-=y;n[a]+=1;n[b]+=1;q[a]+=y*y;q[b]+=y*y
    return S,n,q
A={j:acc(j) for j in J}
sh={}
for i,j in enumerate(J):
    for k in J[i+1:]:
        q=np.zeros(N);m=np.zeros(N)
        for d in R[j].keys()&R[k].keys():
            a,b,y=R[j][d]; _,_,z=R[k][d]; q[a]+=y*z;q[b]+=y*z;m[a]+=1;m[b]+=1
        sh[j,k]=(q,m)
def cov(w):
    C=np.zeros((3,3))
    for i,j in enumerate(J):
        S,n,q=A[j]; C[i,i]=(w*(S*S-q)).sum()/(w*(n*n-n)).sum()
        for l in range(i+1,3):
            k=J[l]; S2,n2,_=A[k]; q12,m12=sh[j,k]
            C[i,l]=C[l,i]=(w*(S*S2-q12)).sum()/(w*(n*n2-m12)).sum()
    return C
rho=lambda C: C/np.sqrt(np.outer(np.diag(C),np.diag(C)))
rng=np.random.default_rng(0)
def report(mask,name):
    w0=mask.astype(float); C=cov(w0); idx=np.flatnonzero(mask); B=[]
    for _ in range(500):
        w=np.bincount(rng.choice(idx,len(idx)),minlength=N).astype(float); B.append(cov(w))
    B=np.array(B)
    with np.errstate(all="ignore"): Rb=np.array([rho(b) for b in B])
    print(f"\n{name}: {len(idx)} decks;  SD of true strength:",{j:f"{np.sqrt(max(C[i,i],0)):.3f}" for i,j in enumerate(J)})
    for i in range(3):
        for l in range(i+1,3):
            lo,hi=np.nanpercentile(Rb[:,i,l],[2.5,97.5]); print(f"   {J[i]:7s} vs {J[l]:7s} rho {rho(C)[i,l]:.3f} [{lo:.3f}, {hi:.3f}]")
report(np.ones(N,bool),"all decks (pretrained, heuristic and 17Lands-search drafts)")
report(isarm==0,"pretrained-drafter decks only")
report((isarm==1)&(armid==0),"heuristic-drafter decks only")
report((isarm==1)&(armid>0),"17Lands-search decks only")
# between-group part: arm vs pretrained mean strength under each judge
for a in range(4):
    for j in J:
        S,n,_=A[j]; m1=(isarm==1)&(armid==a); m0=(isarm==0)&(armid==a)
        print(f"{arms[a]:14s} {j:7s} mean residual arm {S[m1].sum()/n[m1].sum():+.3f} pretrained {S[m0].sum()/n[m0].sum():+.3f}")
