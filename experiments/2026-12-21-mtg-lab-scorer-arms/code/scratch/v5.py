"""Part 3 table: value head at the first decision (chooser, real opening hands, averaged hands) against S, on the 20,000 self-play games."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from scorer_models import base_features, gain, auc
from official import model_s
from sklearn.linear_model import LogisticRegression
R = np.load(W / "sp-c08-first.npy"); M = np.load(W / "current-decks.npy"); nm = np.array(NAMES); X = base_features(M, nm)
a, b, sc = R[:, 0].astype(int), R[:, 1].astype(int), R[:, 2]
ok = (sc != 0) & ~np.isnan(R[:, 5]) & ~np.isnan(R[:, 6]); a, b, y = a[ok], b[ok], (sc[ok] > 0).astype(float); R = R[ok]
of = {k: model_s(X, NAMES, DN / "bridge" / f)[0] for k, f in (("s0", "s0.json"), ("s-c01", "s-c01.json"), ("s-current", "s-current.json"))}
free = X @ np.load(W / "s_ppo.npz")["w"].astype(np.float32); pooled = X @ np.load(W / "s_pooled.npz")["w"].astype(np.float32)
z = np.load(W / "current-values.npz"); Vm = z["H"].mean(1); V0 = z["V0"]
blk = np.arange(len(M)) // 3200 % 4
cols = {"value, no hand (V0)": V0[a] - V0[b], "value, 16 random hands": Vm[a] - Vm[b], "value, the real opening hands": R[:, 5] - R[:, 6], "s0": of["s0"][a] - of["s0"][b], "s-c01": of["s-c01"][a] - of["s-c01"][b], "s-current": of["s-current"][a] - of["s-current"][b],
        "free labels": free[a] - free[b], "pooled": pooled[a] - pooled[b]}
cv = np.arange(len(y)) % 2
def ev(xs, m):
    x = np.stack(xs, 1)[m]; yy = y[m]; c = cv[m]; p = np.zeros(len(yy))
    for h in (0, 1): p[c == h] = LogisticRegression(C=1e6).fit(x[c != h], yy[c != h]).decision_function(x[c == h])
    q = gain(p, yy); return q.mean(), 1.96 * q.std() / len(q) ** .5, auc(p, yy)
gr = {"all games": np.ones(len(y), bool), "both decks from mostly-trained batches": np.isin(blk[a], (1, 2)) & np.isin(blk[b], (1, 2)), "decks s-current never saw (block 3)": (blk[a] == 3) & (blk[b] == 3)}
for g, m in gr.items():
    print(f"-- {g}: {m.sum()} games")
    for k, x in cols.items(): r = ev([x], m); print(f"   {k:32s} gain {r[0]:+.4f} +-{r[1]:.4f}  auc {r[2]:.4f}")
    for k in (("s-current", "value, 16 random hands"), ("s-current", "value, the real opening hands"), ("pooled", "value, the real opening hands")): r = ev([cols[j] for j in k], m); print(f"   {' + '.join(k):52s} gain {r[0]:+.4f} +-{r[1]:.4f}  auc {r[2]:.4f}")
