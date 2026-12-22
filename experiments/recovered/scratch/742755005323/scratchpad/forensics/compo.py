import json,glob,collections,numpy as np
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"
C=json.load(open(D+"human/fdn-cards.json")); L="WUBRG"
def rows(dirs): 
    for p in dirs:
        for i,l in enumerate(open(p+"/pools.jsonl")):
            r=json.loads(l); d=r["drafter"].replace("\\","/").split("/")[-1].replace(".safetensors",""); yield i,d,r["deck"],r["picks"]
g=collections.defaultdict(list); pos=collections.defaultdict(list)
for c in ("c00","c01"):
    for b in sorted(glob.glob(D+f"bridge/gen/{c}/b*/")):
        if not glob.glob(b+"done"): continue
        ct=collections.Counter(); 
        for i,d,k,p in rows([b[:-1]]): g[(c,d)].append((k,p)); ct[d]+=1; pos[(c,b[-7:-1],d)].append(i)
        print(c,b[-7:-1],dict(ct))
x=np.array(pos[("c01","b00001","draft-c00@1")]); print("minority seat pattern (index mod 8, first 24 rooms):",(x%8)[:24],"room",(x//8)[:5])
mi=np.zeros(3200,bool); mi[x]=True
cur=[json.loads(l)["deck"] for l in open(D+"runs/bridge/decks/current.jsonl")]; print(len(cur))
for c0 in (0,25600):
    for rep in (0,4):
        for b in (1,2):
            for i in range(3200):
                if not mi[i]: g[("cur","draft-c06")].append((cur[c0+(rep+b)*3200+i],None))
np.save(S+"minority.npy",mi)
sel=[("heuristic (c00,c01)",g[("c00","bot:heuristic")]+g[("c01","bot:heuristic")]),("pretrained argmax (c00)",g[("c00","net")]),("cycle-0 drafter (c01)",g[("c01","draft-c00")]),("final drafter (c07-8)",g[("cur","draft-c06")])]
def st(d):
    nl=[c for c in d if c in C and not C[c]["land"]]; ld=len(d)-len(nl); cols=collections.Counter()
    for c in nl:
        for k in range(5):
            if C[c]["colors"]>>k&1: cols[k]+=1
    top=sorted(cols,key=lambda k:-cols[k]); main=tuple(sorted(top[:2])); splash=sum(1 for k in cols if k not in main)
    mv=[C[c]["mv"] for c in nl]; gold=sum(bin(C[c]["colors"]).count("1")>1 for c in nl)
    return [ld,len(cols),sum(C[c]["creature"] for c in nl),np.mean(mv),sum(m<=2 for m in mv),sum(m>=5 for m in mv),gold,len(nl)-len(set(nl))],main,cols
lab=["lands","colours","creatures","mean mana value","cards mv<=2","cards mv>=5","gold cards","duplicate copies"]; out={}
print("\nper deck, mean +-95%"); print(f"{'':26s}"+"".join(f"{n[:22]:>25s}" for n,_ in sel)); T=[]
for n,v in sel:
    s=[st(d) for d,_ in v]; T.append(s); out[n]=s
print(f"{'decks':26s}"+"".join(f"{len(v):25d}" for _,v in sel))
for j,l in enumerate(lab): print(f"{l:26s}"+"".join(f"{np.mean([s[0][j] for s in t]):17.2f} +-{1.96*np.std([s[0][j] for s in t])/len(t)**.5:.2f}" for t in T))
for k in range(5): print(f"{'share with main colour '+L[k]:26s}"+"".join(f"{np.mean([k in s[1] for s in t]):25.3f}" for t in T))
pairs=sorted({s[1] for t in T for s in t if len(s[1])==2}); 
for p in pairs: print(f"{'pair '+''.join(L[k] for k in p):26s}"+"".join(f"{np.mean([s[1]==p for s in t]):25.3f}" for t in T))
ent=lambda t:(lambda q:np.exp(-(q*np.log(q)).sum()))(np.array(list(collections.Counter(s[1] for s in t).values()))/len(t)); print(f"{'effective number of pairs':26s}"+"".join(f"{ent(t):25.2f}" for t in T))
names=sorted(c for c in C if not C[c]["basic"]); ix={c:i for i,c in enumerate(names)}
F=[]
for n,v in sel:
    f=np.zeros(len(names)); 
    for d,_ in v:
        for c in d:
            if c in ix: f[ix[c]]+=1
    F.append(f/len(v))
F=np.array(F); np.savez(S+"compo.npz",F=F,names=np.array(names))
def show(t,i,j,k=14):
    d=F[j]-F[i]; o=np.argsort(d); fm=lambda q:", ".join(f"{names[c]} {F[i][c]:.2f}->{F[j][c]:.2f}" for c in q); print(f"\n{t}: total change (half the L1 distance, cards per deck) {np.abs(d).sum()/2:.2f}\n  up:   {fm(o[::-1][:k])}\n  down: {fm(o[:k])}")
show("pretrained -> cycle-0 drafter",1,2); show("cycle-0 -> final drafter",2,3); show("heuristic -> final drafter",0,3,8)
for i,j in ((0,1),(1,2),(2,3),(1,3)): print(sel[i][0],"vs",sel[j][0],"corr of card frequencies",round(np.corrcoef(F[i],F[j])[0,1],3))
