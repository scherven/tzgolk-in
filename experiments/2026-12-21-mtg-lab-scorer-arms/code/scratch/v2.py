import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from scorer_models import base_features, gain, auc, fit_bt
from official import model_s
from sklearn.linear_model import LogisticRegression
R = np.load(W / (sys.argv[1] if len(sys.argv) > 1 else "sp-c08-first.npy")); M = np.load(W / "current-decks.npy")
X = base_features(M, np.array(NAMES)); B = DN / "bridge"
S = {k: model_s(X, NAMES, p)[0] for k, p in (("17L", DN / "human/fdn-deck-model.json"), ("s0", B / "s0.json"), ("s-c01", B / "s-c01.json"), ("s-cur", B / "s-current.json"))}
z = np.load(W / "current-values.npz"); S["V0"] = z["V0"]; S["Vmull"] = z["H"].mean(1)
L = np.load(W / "models/add-f1-w.npz") if (W / "models/add-f1-w.npz").exists() else None
a, b = R[:, 0].astype(int), R[:, 1].astype(int); sc = R[:, 2]; keep = sc != 0; a, b, y = a[keep], b[keep], (sc[keep] > 0).astype(float)
print("games", len(y), "seat0 win", y.mean())
blk = np.arange(len(M)) // 3200 % 4  # 0: mostly P@1, 1, 2: mostly D, 3: mostly D@1
cv = np.arange(len(y)) % 2
def ev(d, y):
    """gain with one scale fitted on the other half"""
    p = np.zeros(len(y))
    for h in (0, 1):
        lr = LogisticRegression(C=1e6).fit(d[cv[:len(y)] != h][:, None], y[cv[:len(y)] != h]); p[cv[:len(y)] == h] = lr.decision_function(d[cv[:len(y)] == h][:, None])
    q = gain(p, y); sl = LogisticRegression(C=1e6).fit(d[:, None], y).coef_[0, 0]
    return q.mean(), 1.96 * q.std() / len(q) ** .5, auc(d, y), sl, q
groups = {"all": np.ones(len(y), bool), "held-out decks (batch%4==3)": (blk[a] == 3) & (blk[b] == 3), "D-D": np.isin(blk[a], (1, 2)) & np.isin(blk[b], (1, 2)), "D/D@1 both": (blk[a] > 0) & (blk[b] > 0),
          "P@1-P@1": (blk[a] == 0) & (blk[b] == 0), "P@1-D": (blk[a] == 0) != (blk[b] == 0)}
print("corr over decks (D blocks):"); k = np.isin(blk, (1, 2)); nm = list(S); C = np.corrcoef(np.stack([S[x][k] for x in nm])); print("      ", nm); [print(n, np.round(r, 2)) for n, r in zip(nm, C)]
print("sd (D blocks):", {n: round(float(S[n][k].std()), 3) for n in nm})
for g, m in groups.items():
    print(f"-- {g}: {m.sum()} games")
    for n in nm:
        r = ev((S[n][a] - S[n][b])[m], y[m]); print(f"   {n:6s} gain {r[0]:+.4f} +-{r[1]:.4f} auc {r[2]:.4f} slope {r[3]:.2f}")
    D2 = np.stack([S["s-cur"][a] - S["s-cur"][b], S["V0"][a] - S["V0"][b], S["Vmull"][a] - S["Vmull"][b]], 1)[m]
    for cols, nn in (((0, 1), "s-cur+V0"), ((0, 2), "s-cur+Vmull")):
        x = D2[:, cols]; yy = y[m]; p = np.zeros(len(yy)); c2 = np.arange(len(yy)) % 2
        for h in (0, 1): p[c2 == h] = LogisticRegression(C=1e6).fit(x[c2 != h], yy[c2 != h]).decision_function(x[c2 == h])
        q = gain(p, yy); lr = LogisticRegression(C=1e6).fit(x, yy); print(f"   {nn:12s} gain {q.mean():+.4f} +-{1.96*q.std()/len(q)**.5:.4f} auc {auc(p, yy):.4f} coefs {np.round(lr.coef_[0], 2)}")
