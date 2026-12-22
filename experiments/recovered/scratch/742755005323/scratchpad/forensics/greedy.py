"""Python port of the scorer's greedy builder (mtg/ai/src/deck_model.rs build/search), checked against `mtg-draft stats`."""
import json, numpy as np
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"; C=json.load(open(D+"human/fdn-cards.json")); BAS=("Plains","Island","Swamp","Mountain","Forest")
DUAL={"Bloodfell Caves":12,"Blossoming Sands":17,"Dismal Backwater":6,"Jungle Hollow":20,"Rugged Highlands":24,"Scoured Barrens":5,"Swiftwater Cliffs":10,"Thornwood Falls":18,"Tranquil Cove":3,"Wind-Scarred Crag":9}  # W1 U2 B4 R8 G16
F=("creatures","cheap","expensive","lands"); f32=np.float32
class Model:
    def __init__(s,p):
        m=json.load(open(p))["model"]; s.w=dict(m["weights"]); s.lw=s.w.pop("#lands",0.0); s.cw=[float(m["colors"].get(str(k),0.0)) for k in range(6)]
        s.shape=[(F.index(g["feature"]),g["upper"],g["w"]) for g in m["shape"]]; q=m["support"]; s.lo=[q[f][0] for f in F]; s.hi=[q[f][1] for f in F]; s.sp=q["spells"]
    def info(s,c): v=C.get(c,{}); return (DUAL.get(c,0) if v.get("land") else v.get("colors",0)),bool(v.get("land")),bool(v.get("creature")) and not v.get("land"),v.get("mv",0)
    def wt(s,c): return s.w.get(c,0.0)
    def shp(s,c): return sum(w[sum(u<c[f] for u in up)] for f,up,w in s.shape)
    def build(s,pool):
        pool=[c for c in pool if c not in BAS]; I={c:s.info(c) for c in set(pool)}
        sp=sorted([c for c in pool if not I[c][1]],key=lambda c:-s.wt(c)); la=sorted([c for c in pool if I[c][1] and s.wt(c)>s.lw],key=lambda c:-s.wt(c))
        smax=sum(max(w) for _,_,w in s.shape); cmax=max(s.cw[:3]); plans=[]; short=[]
        for al in range(32):
            if bin(al).count("1")>2: continue
            cand=[s.wt(c) for c in sp if I[c][0]&~al==0]
            for nl in range(s.lo[3],s.hi[3]+1):
                n=40-nl
                if n<s.sp[0] or n>s.sp[1]: continue
                if len(cand)<n: short.append((al,nl)); continue
                L=[c for c in la if I[c][0]&~al==0]; k=min(len(L),nl); plans.append((sum(cand[:n])+sum(s.wt(c) for c in L[:k])+s.lw*(nl-k)+cmax+smax,al,nl))
        plans.sort(key=lambda t:-t[0]); best=None
        for b,al,nl in plans:
            if best and b<=best[0]: break
            r=s.search([c for c in sp if I[c][0]&~al==0],[c for c in la if I[c][0]&~al==0],nl,I)
            if best is None or r[0]>best[0]: best=r
        if best: return best
        for al,nl in short:
            r=s.search([c for c in sp if I[c][0]&~al==0],[c for c in la if I[c][0]&~al==0],nl,I)
            if best is None or r[0]>best[0]: best=r
        return best or (0.0,[])
    def search(s,cand,L,nl,I):
        n=min(40-nl,len(cand)); miss=40-nl-n; ft=[(int(I[c][2]),int(I[c][3]<=2),int(I[c][3]>=5)) for c in cand]; w=[s.wt(c) for c in cand]; ch=[i<n for i in range(len(cand))]
        c=[0,0,0]; p=[0]*5; ws=0.0
        for i in range(n):
            for k in range(3): c[k]+=ft[i][k]
            for k in range(5): p[k]+=I[cand[i]][0]>>k&1
            ws+=w[i]
        k0=min(len(L),nl); lwt=sum(s.wt(x) for x in L[:k0])+s.lw*(nl-k0)
        memo={}
        def obj(c,p,ws):
            key=(c[0],c[1],c[2]); 
            if key not in memo:
                off=miss+sum(max(s.lo[f]-c[f],0)+max(c[f]-s.hi[f],0) for f in range(3)); memo[key]=s.shp([*key,nl])-0.1*off
            return ws+lwt+s.cw[sum(x>0 for x in p)]+memo[key]
        cur=obj(c,p,ws)
        for _ in range(64):
            b=None
            for o in range(len(cand)):
                if not ch[o]: continue
                for i in range(len(cand)):
                    if ch[i]: continue
                    c2=[c[k]-ft[o][k]+ft[i][k] for k in range(3)]; mo,mi=I[cand[o]][0],I[cand[i]][0]; p2=p if mo==mi else [p[k]-(mo>>k&1)+(mi>>k&1) for k in range(5)]
                    v=obj(c2,p2,ws-w[o]+w[i])
                    if v>cur+1e-6 and (b is None or v>b[0]): b=(v,o,i,c2,p2)
            if b is None: break
            cur,o,i,c,p=b; ch[o]=False; ch[i]=True; ws+=w[i]-w[o]
        return cur,[x for x,y in zip(cand,ch) if y]+L[:k0]
if __name__=="__main__":
    import time,sys
    S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; m=Model(D+"bridge/s-current.json"); ok=n=0; t=time.time(); bad=[]
    for l in open(S+"stats-dr-final.jsonl"):
        for q in json.loads(l)["game"]["seats"]:
            r=m.build(q["picks"]); n+=1; same=sorted(r[1])==sorted(q["deck"]); ok+=same
            if not same: bad.append((round(r[0],4),sorted(set(r[1])^set(q["deck"]))))
    print(f"{ok}/{n} decks identical to the Rust builder, {1000*(time.time()-t)/n:.0f} ms each"); print(bad[:5])
