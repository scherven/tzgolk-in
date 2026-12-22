# Copied verbatim from mtg/data.nosync/lab/ppo-noise/worth_full.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""ppo_noise.py worth, with whole gradient vectors (no sketch): first-order
win-rate points of 60 Adam steps along the true lambda = 0.8 gradient, judged
by lambda = 1 and by itself. usage: worth_full.py GRADS-DIR"""
import sys, json
from pathlib import Path
import numpy as np
O = Path(sys.argv[1]); norm = json.loads((O / "norm.json").read_text())
fs = sorted(O.glob("c[0-9][0-9][0-9].npz"))
g = lambda v: np.nan_to_num(np.stack([np.load(f)["full_" + v].astype(np.float32) for f in fs]))
P8, P1 = g("gae0.8"), g("gae1.0")
r8, r1 = np.load(O / "v-gae0.8.npy"), np.load(O / "v-gae1.0.npy")
pts = 100 / 4 * norm["dec_per_game"] / 2 * 3e-4 * 60
n = len(fs); off = ~np.eye(n, dtype=bool)
def U(A, B):
    C = (A.astype(np.float64) if False else A) @ B.T
    C = C.astype(np.float64)
    j = np.array([C[np.ix_(k, k)][~np.eye(n - 1, dtype=bool)].mean() for k in [np.delete(np.arange(n), i) for i in range(n)]])
    return C[off].mean(), j
se = lambda j: 1.96 * np.sqrt((n - 1) / n * ((j - j.mean()) ** 2).sum())
real, jr = U(P1 * r1 * norm["gae1.0"][1], P8)
own, jo = U(P8 * r8 * norm["gae0.8"][1], P8)
one, j1 = U(P1 * r1 * norm["gae1.0"][1], P1)
print(f"{O.name}, {n} chunks, whole vectors: step along lambda 0.8: judged by lambda 1 {real*pts:+.2f} +- {se(jr*pts):.2f}, by itself {own*pts:+.2f} +- {se(jo*pts):.2f}, real share {real/own:.2f} +- {se(jr/jo):.2f};"
      f" along lambda 1: {one*pts:+.2f} +- {se(j1*pts):.2f}")
