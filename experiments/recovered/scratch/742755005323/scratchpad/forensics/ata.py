import json,glob,collections,numpy as np
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"
C=json.load(open(D+"human/fdn-cards.json")); names=sorted(c for c in C if not C[c]["basic"]); ix={c:i for i,c in enumerate(names)}
def ata(seqs):
    n=np.zeros((len(seqs)//1,0)) if 0 else None; s=np.zeros(len(names)); k=np.zeros(len(names)); s2=np.zeros(len(names)); m=0
    for p in seqs:
        m+=1
        for i,c in enumerate(p):
            if c in ix: t=i%14+1; s[ix[c]]+=t; s2[ix[c]]+=t*t; k[ix[c]]+=1
    return s/np.maximum(k,1),k,np.sqrt(np.maximum(s2/np.maximum(k,1)-(s/np.maximum(k,1))**2,0)/np.maximum(k,1)),m
G=collections.defaultdict(list)
for c in ("c00","c01"):
    for b in sorted(glob.glob(D+f"bridge/gen/{c}/b*/")):
        if not glob.glob(b+"done"): continue
        rows=[json.loads(l) for l in open(b+"pools.jsonl")]; ct=collections.Counter(r["drafter"] for r in rows)
        for r in rows:
            if ct[r["drafter"]]>=2800: G[(c,r["drafter"].replace("\\","/").split("/")[-1].replace(".safetensors",""))].append([x["card"] if isinstance(x,dict) else x for x in r["picks"]])
for f in ("self-j7d1",):
    for l in open(D+f"bridge/phase0/{f}.jsonl"):
        r=json.loads(l)
        for a,p in zip(r["agents"],r["picks"]):
            if "pick=" in a: G[("pods","final")].append([x["card"] for x in p])
for l in open(D+"mac-program/judge/bot/bot-heuristic/decks.jsonl"): break
R={k:ata(v) for k,v in G.items()}
for k,v in R.items(): print(k,"drafts",v[3],"example length",len(G[k][0]))
P,D0,D6=R[("c00","net")],R[("c01","draft-c00")],R[("pods","final")]
ok=(P[1]>=60)&(D0[1]>=60)&(D6[1]>=60); print("cards compared",ok.sum())
def cmp(t,a,b,k=16):
    d=b[0]-a[0]; se=np.sqrt(a[2]**2+b[2]**2); o=[i for i in np.argsort(d) if ok[i]]; w=np.minimum(a[1],b[1])*ok
    print(f"\n{t}: corr of average pick {np.corrcoef(a[0][ok],b[0][ok])[0,1]:.3f}, mean |change| {np.average(np.abs(d),weights=w):.2f} picks")
    fm=lambda q:", ".join(f"{names[i]} {a[0][i]:.1f}->{b[0][i]:.1f}" for i in q); print("  taken earlier:",fm(o[:k])); print("  taken later:  ",fm(o[::-1][:k]))
cmp("pretrained -> cycle-0 drafter",P,D0); cmp("cycle-0 -> final",D0,D6); cmp("pretrained -> final",P,D6,6)
# do later moves continue or undo the first ones?
d1=(D0[0]-P[0])[ok]; d2=(D6[0]-D0[0])[ok]; print("\ncorr of (cycle-0 change) with (later change):",round(np.corrcoef(d1,d2)[0,1],3))
# against the scorer's card weights
nm=json.load(open(S+"names.json")); W=np.load(S+"weights.npz"); wi={n:i for i,n in enumerate(nm)}
def fw(p): m=json.load(open(p))["model"]["weights"]; return np.array([m.get(n,0.0) for n in names])
for t,w in (("s0",fw(D+"bridge/s0.json")),("s-current",fw(D+"bridge/s-current.json"))):
    print(f"corr of -(average pick) with {t} card weight: pretrained {np.corrcoef(-P[0][ok],w[ok])[0,1]:.3f}  cycle-0 {np.corrcoef(-D0[0][ok],w[ok])[0,1]:.3f}  final {np.corrcoef(-D6[0][ok],w[ok])[0,1]:.3f}")
typ=np.array(["land" if C[n]["land"] else ("creature" if C[n]["creature"] else "other spell") for n in names]); 
for t in ("creature","other spell","land"):
    m=ok&(typ==t); print(f"average pick of {t:12s} ({m.sum()} cards): pretrained {P[0][m].mean():.2f}  cycle-0 {D0[0][m].mean():.2f}  final {D6[0][m].mean():.2f}")
np.savez(S+"ata.npz",names=np.array(names),P=P[0],D0=D0[0],D6=D6[0],ok=ok)
