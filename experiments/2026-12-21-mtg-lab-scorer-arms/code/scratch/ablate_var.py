import json, numpy as np, collections
rows=[json.loads(l) for l in open("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/bridge/phase0/ablate/games.jsonl")]
# y[deck, opp, variant, deal]
V=collections.defaultdict(dict)
for r in rows:
    g={}
    for d,seat,s in r["games"]:
        if seat==0: g[d]=s
    V[(r["deck"],r["oi"])][r["card"] or ""]=g
decks=sorted({k[0] for k in V}); print(len(V),"pairs",len(decks),"decks", collections.Counter(len(v) for v in V.values()))
Y=np.full((200,4,6,10),np.nan)
for (d,o),v in V.items():
    vs=[""]+sorted(k for k in v if k!="")
    deals=sorted(v[""].keys())
    for a,k in enumerate(vs):
        dl=v[k]
        assert set(dl)==set(deals),(d,o,k)
        for b,x in enumerate(deals): Y[d,o,a,b]=dl[x]
# seat of X: deal%2
print("nan",np.isnan(Y).sum(),"mean",np.nanmean(Y))
R=Y-np.nanmean(Y)
ok=~np.isnan(R).any((2,3)); print("full pairs",ok.sum())
R=np.nan_to_num(R)
def boot(f,n=500,seed=0):
    rng=np.random.default_rng(seed); e=f(np.arange(200)); b=[f(rng.integers(0,200,200)) for _ in range(n)]; return e,np.percentile(b,[2.5,97.5],axis=0)
def comps(idx):
    r=R[idx]                      # D,O,A,B
    m=r.mean(2)                   # average over the 6 variants (1-card swaps) -> D,O,B
    # total var of a single game, variant averaged var
    s=m.sum(2); s2=(m**2).sum(2); B=m.shape[2]
    pair=((s**2-s2)/(B*(B-1))).mean()             # Var(p_XO): different deals, same pair
    ps=m.mean(2); q=ps.sum(1); q2=(ps**2).sum(1); O=ps.shape[1]
    vx=((q**2-q2)/(O*(O-1))).mean()               # Var(X effect): different opponents
    deal=(m**2).mean()-pair                        # deal variance (shuffles) incl. averaged-out variant noise
    # same deal, different variants
    A=r.shape[2]; sa=r.sum(2); same=((sa**2-(r**2).sum(2))/(A*(A-1))).mean()
    return np.array([pair,vx,pair-2*vx,same-pair,(r**2).mean()-same,(r**2).mean()])
e,ci=boot(comps)
for n,a,l,h in zip(["Var(p) of a pair","Var(deck X)","matchup = pair - 2*deck","shuffles shared by variants","rest (one card changed)","total"],e,ci[0],ci[1]): print(f"{n:32s} {a:.4f} [{l:.4f}, {h:.4f}]")
