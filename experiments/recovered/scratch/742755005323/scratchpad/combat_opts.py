"""Which attack and block sizes were offered and chosen in logged self-play (c08)?"""
import sys, collections, json, numpy as np
from pathlib import Path
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/"
def extras(d):
    rd = lambda n, t: np.fromfile(d / n, t)
    nl = rd("nlegal.u16", np.uint16).astype(int); N = len(nl)
    tn = rd("tok.n.u16", np.uint16).astype(int); npair = rd("tok.npair.u8", np.uint8).astype(int)
    return dict(tok_off=np.r_[0, np.cumsum(tn)], tok_f=rd("tok.f.i8", np.int8).reshape(-1, 26), npair=npair,
                act_off=np.r_[0, np.cumsum(nl)], pair_off=np.r_[0, np.cumsum(npair)], pair=rd("tok.pair.i8", np.int8).reshape(-1, 2))
att, blk = [], []
games = set(); 
for c in sys.argv[1:]:
    for d in sorted(Path(R+"mtg/data.nosync/lab/sp-c08/"+c).glob("s*")):
        x = extras(d); kind = np.fromfile(d/"kind.u8", np.uint8); act = np.fromfile(d/"act.u16", np.uint16) if (d/"act.u16").exists() else None
        g = np.fromfile(d/"game.u32", np.uint32) if (d/"game.u32").exists() else None
        if g is not None: games |= {(c, d.name, int(v)) for v in np.unique(g)}
        for i in np.flatnonzero((kind==1)|(kind==2)):
            a0, a1 = x["act_off"][i], x["act_off"][i+1]
            f = x["tok_f"][x["tok_off"][i]:x["tok_off"][i+1]]
            sizes = x["npair"][a0:a1]; ch = sizes[act[i]] if act is not None and act[i] < len(sizes) else -1
            bf = (f[:,0]==1); cr = (f[:,19] & 1)==1
            if kind[i]==1:
                att.append((max(sizes), len(set(sizes)-{0,1}), ch, a1-a0))
            else:
                atk = int((bf & cr & (f[:,1]==0) & (f[:,12]==1)).sum())
                # blockers that can block something: distinct first tokens over the single-pair options
                pr = [x["pair"][x["pair_off"][k]:x["pair_off"][k+1]] for k in range(a0,a1)]
                bl = {int(p[0]) for q in pr for p in q}; at = {int(p[1]) for q in pr for p in q}
                blk.append((len(bl), len(at), max(sizes), ch, atk))
print("games", len(games), "files", sorted(p.name for p in d.iterdir())[:40])
att = np.array(att); blk = np.array(blk)
print("attack decisions", len(att))
print(" eligible attackers (largest set offered):", collections.Counter(att[:,0].tolist()).most_common(9))
print(" share with 3+ eligible (partial attacks exist but aren't offered):", (att[:,0]>=3).mean().round(3))
for n in range(1,8):
    m = att[:,0]==n
    if m.sum(): print(f"  {n} eligible: {m.sum():6d}  chose none {np.mean(att[m,2]==0):.3f}  one {np.mean(att[m,2]==1):.3f}  all {np.mean(att[m,2]==n):.3f}")
print("block decisions", len(blk))
print(" share with 2+ blockers and 2+ blockable attackers:", ((blk[:,0]>=2)&(blk[:,1]>=2)).mean().round(3))
print(" share with 2+ blockers (gang block or two blocks possible):", (blk[:,0]>=2).mean().round(3))
print(" largest block offered:", collections.Counter(blk[:,2].tolist()).most_common(6))
for a in range(1,7):
    m = (blk[:,0]>=2)&(blk[:,1]==a)
    if m.sum(): print(f"  {a} blockable attackers, 2+ blockers: {m.sum():6d}  chose no block {np.mean(blk[m,3]==0):.3f}  one blocker {np.mean(blk[m,3]==1):.3f}")
