"""Staleness (scorer fitted on early / late play) and transfer of the free-label scorer to the label sets."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit
from official import model_s
import warnings; warnings.filterwarnings("ignore")
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy"); hit = np.load(D / "decks0-in-gena.npy"); z = np.load(D / "labels.npz")
who0 = z["who"][hit]; names = z["names"]; X = bf(M, names); N = len(M)
k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)
G = np.stack([g["a"][k], g["b"][k], np.where(g["s0"][k] > 0, 2, 0), g["it"][k]], 1).astype(np.int64)
fold = np.random.default_rng(1).permutation(N) % 5
isT = (fold[G[:, 0]] < 4) & (fold[G[:, 1]] < 4); isV = (fold[G[:, 0]] == 4) | (fold[G[:, 1]] == 4)
def test(s, c, games):
    d = s[games[:, 0]] - s[games[:, 1]] + c; y = games[:, 2] / 2.; q = gain(d, y); return q.mean(), 1.96 * q.std() / len(q) ** .5, auc(d, y), q
W_ = {}
for nm, lo, hi in (("early 0-350", 0, 350), ("late 1500-1966", 1500, 1966)):
    f = D / f"s_ppo_{lo}_{hi}.npz"
    if f.exists(): q = np.load(f); W_[nm] = (q["w"], float(q["c"])); continue
    t = G[isT & (G[:, 3] >= lo) & (G[:, 3] < hi)]; w, c, _ = fit(X, t, 0.1, iters=5); np.savez(f, w=w, c=c); W_[nm] = (w, c); print(nm, len(t), "games fitted", flush=True)
s_gen = np.load(D / "s_additive_oof.npz")["s"][hit]
for tn, lo, hi in (("test on early games", 0, 350), ("test on late games", 1500, 1966)):
    t = G[isV & (G[:, 3] >= lo) & (G[:, 3] < hi)]; res = {}
    for nm, (w, c) in W_.items(): res[nm] = test(X @ w.astype(np.float32), c, t)
    res["gen-a labels (gae08 argmax)"] = test(s_gen, 0, t)
    print(tn, len(t)); base = res["late 1500-1966" if lo else "early 0-350"][3]
    for nm, r in res.items(): e = r[3] - base; print(f"   {nm:28s} gain {r[0]:.4f}+-{r[1]:.4f} auc {r[2]:.4f}  minus matched {e.mean():+.5f}+-{1.96*e.std()/len(e)**.5:.5f}")
# transfer to the label sets
XL = None
q = np.load(D / "s_ppo.npz"); GL = z["games"]; GL = GL[GL[:, 2] != 1]; who, src = z["who"], z["src"]; T = ["H", "P", "P1", "D", "D1"]
use = np.flatnonzero(src >= 1); X1 = bf(z["deck"][use], names); S = {}
def put(v): a = np.full(len(src), np.nan, np.float32); a[use] = v; return a
S["free labels, all"] = put(X1 @ q["w"].astype(np.float32)); S["free, late"] = put(X1 @ W_["late 1500-1966"][0].astype(np.float32))
of = np.load(D / "s_official.npz"); S["s0 (gen-a labels)"] = of["s0"]; S["s-c01 (gen-a+c00 labels)"] = of["s-c01"]; S["s-current (D labels)"] = of["s-current(c09)"]
for sm, sn, a, b in ((1, "c00", 2, 2), (2, "c01", 2, 2), (2, "c01", 3, 3)):
    t = GL[(src[GL[:, 0]] == sm)]; t = t[(who[t[:, 0]] == a) & (who[t[:, 1]] == b)]; print(f"-- label set {sn} {T[a]}-{T[b]}: {len(t)} games")
    for nm, s in S.items():
        d = s[t[:, 0]] - s[t[:, 1]]; y = t[:, 2] / 2.; sl = np.polyfit(d, y - .5, 1)[0] * 4; qg = gain(d * sl, y); print(f"   {nm:28s} gain (rescaled) {qg.mean():.4f}+-{1.96*qg.std()/len(qg)**.5:.4f} auc {auc(d, y):.4f} slope {sl:.2f}")
