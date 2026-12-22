"""Block moves that look identical to the net: do they differ in the fight's outcome? (sp-c08 chunks with tok.pair)"""
import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np
import net_study as S
C = {k: i for i, k in enumerate("zone mine own tapped sick power tough damage plus minus other loyalty attacking blocked blocking token down attached blocks types kwa kwb mv colours stack can".split())}
chunks = [c for c in sorted((S.LAB / "sp-c08").glob("c0*")) if (c / "s05/tok.pair.i8").exists()][:3]
print([c.name for c in chunks])
KWA = ["Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample"]
tot = dict(n=0, twin=0, twin_diff=0, twin_diffcard=0, groups=0, gdiff=0, chosen_twin=0, chosen_diff=0)
act_tot = {}
spec = S.load_spec()
def fight(a, b):
    """Who dies when b blocks a alone (power, toughness, damage, first strike, deathtouch): (attacker dies, blocker dies)"""
    fs = lambda x: bool(x[C["kwa"]] & 2 or x[C["kwa"]] & 4)
    dt = lambda x: bool(x[C["kwa"]] & 8)
    ind = lambda x: bool(x[C["kwb"]] & 32)
    lethal = lambda x, y: x[C["power"]] > 0 and not ind(y) and (dt(x) or x[C["power"]] >= y[C["tough"]] - y[C["damage"]])
    ka, kb = lethal(b, a), lethal(a, b)
    if fs(a) and not fs(b) and kb: ka = False
    if fs(b) and not fs(a) and ka: kb = False
    return ka, kb
for c in chunks:
    for s in sorted(c.glob("s0*")):
        rd = lambda n, t: np.fromfile(s / n, t)
        kind, nl, act = rd("kind.u8", np.uint8), rd("nlegal.u16", np.uint16).astype(int), rd("act.u16", np.uint16).astype(int)
        n, f = rd("tok.n.u16", np.uint16).astype(int), rd("tok.f.i8", np.int8).reshape(-1, 26)
        ids = rd("tok.id.u16", np.uint16)
        npair, pair = rd("tok.npair.u8", np.uint8).astype(int), rd("tok.pair.i8", np.int8).reshape(-1, 2)
        af = rd("afeat.u8", np.uint8).reshape(nl.sum(), -1)
        lo, to, po = np.r_[0, nl.cumsum()], np.r_[0, n.cumsum()], np.r_[0, npair.cumsum()]
        legal = rd("legal.u16", np.uint16)
        for r in np.flatnonzero(kind == 2):
            a, b = lo[r], lo[r + 1]
            T, I = f[to[r]:to[r + 1]], ids[to[r]:to[r + 1]]
            tot["n"] += 1
            A = af[a:b].copy(); A[:, 70:] = 0  # without the place in the list
            key = [y.tobytes() for y in A]
            groups = {}
            for j, k in enumerate(key): groups.setdefault(k, []).append(j)
            res = lambda j: tuple(sorted(((int(T[q[0]][C["power"]]), int(T[q[0]][C["tough"]])),) + fight(T[q[1]], T[q[0]]) + (int(T[q[1]][C["power"]]),) for q in pair[po[a + j]:po[a + j + 1]]))
            cards = lambda j: tuple(sorted((int(I[q[0]]), int(I[q[1]])) for q in pair[po[a + j]:po[a + j + 1]]))
            tw = [g for g in groups.values() if len(g) > 1]
            if tw:
                tot["twin"] += 1
                d = [len({res(j) for j in g}) > 1 for g in tw]
                e = [len({cards(j) for j in g}) > 1 for g in tw]
                tot["twin_diff"] += any(d); tot["twin_diffcard"] += any(e)
                tot["groups"] += len(tw); tot["gdiff"] += sum(d)
            ch = groups[key[act[r]]] if act[r] < b - a else None
            if ch and len(ch) > 1:
                tot["chosen_twin"] += 1
                tot["chosen_diff"] += len({res(j) for j in ch}) > 1
print(tot)
