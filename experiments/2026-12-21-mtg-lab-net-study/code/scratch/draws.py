"""Drawn (unfinished) games in the study's data, and a check of the bootstrap product."""
import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np
import net_study as S

t = dict(np.load(S.OUT / "test.npz"))
g, first = np.unique(t["game"], return_index=True)
y = t["y"][first]
print("test: games", len(g), "drawn", int((y == 0).sum()), "decisions in drawn games", int((t["y"] == 0).sum()), "longest", int((t["y"] == 0).sum() / max(1, (y == 0).sum())))
n = d = 0
for c in S.chunk_dirs(S.LAB / "sp-c08"):
    for s in sorted(c.glob("s0*")):
        a = np.fromfile(s / "gscore.f32", np.float32).reshape(-1, 2)
        n += len(a)
        d += int((a[:, 0] == a[:, 1]).sum())
print("sp-c08: games", n, "drawn", d)
P = S.Paired()
x = P.load("c08")["p"].astype(np.float64)
v, b = P.mean(x)
s, k = P.sums(x), P.sums(np.ones(len(x)))
b2 = np.array([(P.w[i] * s).sum() / (P.w[i] * k).sum() for i in range(50)])
print("bootstrap product by hand: max difference", np.abs(b[:50] - b2).max())
