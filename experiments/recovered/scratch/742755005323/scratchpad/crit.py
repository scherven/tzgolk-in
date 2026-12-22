"""Would the critic gain from knowing the decks? Result ~ value head alone, + S of the mover's deck, + S of both decks, by turn of the game (20,000 self-play games of the final net)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig
from vlib import pair_of
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
import warnings; warnings.filterwarnings("ignore")
v = np.load(D / "vals-c08.npz"); M = np.load(D / "current-decks.npy"); nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS)
s = bf(M, nm) @ np.load(D / "s_pooled.npz")["w"].astype(np.float32); s = (s - s.mean()).astype(float); a, b = pair_of(v["deal"], len(M)); S2 = np.stack([s[a], s[b]], 1)
g, mv, t = v["g"], v["mv"].astype(int), v["turn"].astype(int); y = v["score"][g] * np.where(mv == 0, 1, -1); ok = y != 0; p = np.clip((1 + v["v"].astype(float)) / 2, .005, .995); L = np.log(p / (1 - p)); own, opp = S2[g, mv], S2[g, 1 - mv]; yy = (y > 0).astype(float)
def fit(X, r):
    X = np.column_stack([np.ones(len(r)), X]); w = np.zeros(X.shape[1])
    for _ in range(25): q = sig(X @ w); w += np.linalg.solve((X * (q * (1 - q))[:, None]).T @ X + 1e-9 * np.eye(len(w)), X.T @ (r - q))
    return w, gain(X @ w, r)
print("one decision per player and turn (the first); gain in nats over a coin; the extra terms' gain with 95% interval, games as clusters")
print(f"{'turn':>9s} {'positions':>9s} {'value head':>10s} {'+ S own deck':>22s} {'+ S both decks':>22s}   coefficients: logit(V), S own, S opp (S in logits)")
first = np.unique(g.astype(np.int64) * 200 + t * 2 + mv, return_index=True)[1]; first = first[ok[first]]
for lo, hi in ((0, 0), (1, 1), (2, 2), (3, 4), (5, 6), (7, 8), (9, 10), (11, 14), (15, 30), (0, 99)):
    k = first[(t[first] >= lo) & (t[first] <= hi)]
    if len(k) < 2000: continue
    r = yy[k]; w0, q0 = fit(L[k][:, None], r); w1, q1 = fit(np.column_stack([L[k], own[k]]), r); w2, q2 = fit(np.column_stack([L[k], own[k], opp[k]]), r); u, inv = np.unique(g[k], return_inverse=True)
    ci = lambda e: 1.96 * (np.bincount(inv, e - e.mean()) ** 2).sum() ** .5 / len(e)
    print(f"{('all' if hi == 99 else f'{lo}-{hi}'):>9s} {len(k):9d} {q0.mean():10.4f} {(q1-q0).mean():+12.4f} +-{ci(q1-q0):.4f} {(q2-q0).mean():+12.4f} +-{ci(q2-q0):.4f}   {w2[1]:.2f} {w1[2]:+.2f} | {w2[2]:+.2f} {w2[3]:+.2f}")
# explained variance of the result, all decisions
k = np.flatnonzero(ok); y1 = np.where(yy[k] > 0, 1., -1.); base = v["v"][k].astype(float)
for nme, X in (("value head as it is", None), ("value head, rescaled", base[:, None]), ("+ S own", np.column_stack([base, own[k]])), ("+ S own and opp", np.column_stack([base, own[k], opp[k]])), ("+ the same x turn", np.column_stack([base, own[k], opp[k], own[k] * t[k], opp[k] * t[k], base * t[k]]))):
    if X is None: e = y1 - base
    else: A = np.column_stack([np.ones(len(y1)), X]); e = y1 - A @ np.linalg.lstsq(A, y1, rcond=None)[0]
    print(f"   explained variance of the result over all {len(k)} decisions, {nme:24s} {1 - e.var() / y1.var():.4f}")
