"""Additive scorer fitted on the play run's own games: held out by deck. Matched refit, learning curve, staleness, transfer to label sets."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit
import warnings; warnings.filterwarnings("ignore")
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy"); hit = np.load(D / "decks0-in-gena.npy"); z = np.load(D / "labels.npz")
who = z["who"][hit]; names = z["names"]; X = bf(M, names); N = len(M)
k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)
G = np.stack([g["a"][k], g["b"][k], np.where(g["s0"][k] > 0, 2, 0), g["it"][k]], 1).astype(np.int64)
fold = np.random.default_rng(1).permutation(N) % 5     # fold 4 = test decks
tr = G[(fold[G[:, 0]] < 4) & (fold[G[:, 1]] < 4)]; te = G[(fold[G[:, 0]] == 4) & (fold[G[:, 1]] == 4)]
mix = G[(fold[G[:, 0]] == 4) != (fold[G[:, 1]] == 4)]
print("train games", len(tr), "test-test", len(te), "test-train", len(mix))
def resid_V(w, c, games, decks):
    s = X @ w.astype(np.float32); d = s[games[:, 0]] - s[games[:, 1]] + c; e = games[:, 2] / 2. - sig(d)
    i = np.r_[games[:, 0], games[:, 1]]; r = np.r_[e, -e]; key = who[i] * 2 + np.r_[np.zeros(len(e)), np.ones(len(e))].astype(int); m = np.bincount(key, r) / np.maximum(np.bincount(key), 1); r = r - m[key]
    n = np.bincount(i, minlength=N).astype(float); s1 = np.bincount(i, r, minlength=N); s2 = np.bincount(i, r * r, minlength=N); A, B = (s1**2 - s2)[decks], (n * (n - 1))[decks]
    T = A.sum() / B.sum(); q = (A - T * B) / B.mean(); return T, 1.96 * q.std() / len(A) ** .5
def test(w, c, games):
    s = X @ w.astype(np.float32); d = s[games[:, 0]] - s[games[:, 1]] + c; y = games[:, 2] / 2.; q = gain(d, y); return q.mean(), 1.96 * q.std() / len(q) ** .5, auc(d, y)
t = time.time(); w, c, _ = fit(X, tr, 0.1, iters=5); np.savez(D / "s_ppo.npz", w=w, c=c); print("fit %.0fs" % (time.time() - t))
dk = np.flatnonzero((fold == 4) & (who == 2)); allg = np.concatenate([te, mix])
print("matched additive: test gain %.4f+-%.4f auc %.4f" % test(w, c, te), " V left after it %.5f+-%.5f" % resid_V(w, c, allg, dk))
q = np.load(D / "s_additive_oof.npz")
w0 = np.load(D / "s_ppo.npz")["w"]
rng = np.random.default_rng(0); o = rng.permutation(len(tr))
for n in (3000, 10000, 30000, 100000, 300000):
    ww, cc, _ = fit(X, tr[o[:n]], 0.1, iters=6); r = test(ww, cc, te); v = resid_V(ww, cc, allg, dk); print(f"  games {n:7d}  gain {r[0]:.4f}+-{r[1]:.4f} auc {r[2]:.4f}  V left {v[0]:.5f}+-{v[1]:.5f}", flush=True)
r = test(w, c, te); print("  games %7d  gain %.4f+-%.4f auc %.4f" % ((len(tr),) + r))
