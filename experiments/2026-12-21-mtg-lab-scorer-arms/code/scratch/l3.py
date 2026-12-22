"""Fit the additive scorer on results or on the value head's verdict at turn t (same 20,000 games); test on real results of other decks."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from vlib import pair_of
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "vals-c08.npz"); M = np.load(D / "current-decks.npy"); n = len(M); nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS)
X = bf(M, np.array(nm)); a, b = pair_of(z["deal"], n); y = z["score"].astype(float); N = len(y); g, mv, turn, v = z["g"].astype(np.int64), z["mv"].astype(int), z["turn"].astype(int), z["v"]
last = np.zeros(N, int); np.maximum.at(last, g, turn); nd = np.bincount(g, minlength=N)
L = np.load(D / "labels.npz"); GL = L["games"]; GL = GL[GL[:, 2] != 1]; who, src = L["who"], L["src"]; use = np.flatnonzero(src >= 1); XL = bf(L["deck"][use], np.array(nm)); inv = np.full(len(src), -1); inv[use] = np.arange(len(use))
tests = {}
for k, sm, p, q in (("c01 D-D", 2, 3, 3), ("c01 P1-P1", 2, 2, 2), ("c00 P1-P1", 1, 2, 2)):
    t = GL[src[GL[:, 0]] == sm]; t = t[(who[t[:, 0]] == p) & (who[t[:, 1]] == q)]; tests[k] = (inv[t[:, 0]], inv[t[:, 1]], t[:, 2] / 2.)
def soft_fit(ia, ib, t, C=0.1, iters=8):
    """logistic with soft targets t in [0, 1]"""
    x = (X[ia] - X[ib]).astype(np.float32); th = np.zeros(x.shape[1]); R = 1 / C
    for _ in range(iters):
        p = sig(x @ th.astype(np.float32)).astype(float); gr = x.T @ (p - t).astype(np.float32) + R * th; H = (x * (p * (1 - p)).astype(np.float32)[:, None]).T @ x + R * np.eye(len(th)); d = np.linalg.solve(H.astype(float), gr); th -= d
        if np.abs(d).max() < 1e-5: break
    return th
sig = lambda x: 1 / (1 + np.exp(-x))
def target(t):
    if t is None: return y
    k = np.flatnonzero(turn <= t); W_ = np.zeros((N, 2)); W_[g[k], mv[k]] = v[k]; w = (W_[:, 0] - W_[:, 1]) / 2; return np.where(last <= t, y, w)
def cost(t):
    if t is None: return 1.0
    k = turn <= t; return np.where(last <= t, nd, np.bincount(g[k], minlength=N)).sum() / nd.sum()
print("label                  games  cost(full games)   " + "   ".join(f"{k:>24s}" for k in tests))
base = None
for tn, t in (("results", None), ("value after turn 1", 1), ("value after turn 4", 4), ("value after turn 6", 6), ("value after turn 8", 8), ("value after turn 10", 10), ("value after turn 12", 12), ("value after turn 14", 14)):
    w_ = target(t); lab = (w_ + 1) / 2
    for m in (5000, 20000):
        # the fitted scale of a shrunken label is refitted on each test set (one number)
        best = {}
        th = soft_fit(a[:m], b[:m], lab[:m], 0.1 if t is None else 0.1); sL = XL @ th.astype(np.float32); out = []
        for k, (ia, ib, yy) in tests.items():
            d = sL[ia] - sL[ib]; sl = np.polyfit(d, yy - .5, 1)[0] * 4; q = gain(d * sl, yy); out.append(f"{q.mean():.4f}+-{1.96*q.std()/len(q)**.5:.4f} auc {auc(d, yy):.4f}")
        print(f"{tn:20s}  {m:6d}   {cost(t)*m:8.0f}         " + "   ".join(out), flush=True)
