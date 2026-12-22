"""True deck strength from the play run's own games: 30,000 decks, ~131 games each."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
import warnings; warnings.filterwarnings("ignore")
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy"); hit = np.load(D / "decks0-in-gena.npy"); z = np.load(D / "labels.npz")
who = z["who"][:][hit]; names = z["names"]; q = np.load(D / "s_additive_oof.npz"); sO = q["s"][hit]   # refit scorer, held out by batch, judge gae08 (+c00)
N = len(M); self_ = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)
a, b, it, y = g["a"][self_], g["b"][self_], g["it"][self_], (g["s0"][self_] > 0).astype(float)
print("self-play games", len(y), "seat0 win", y.mean())
def stats(a, b, y, d=None):
    r = y - (y.mean() if d is None else sig(d)); i = np.concatenate([a, b]); rr = np.concatenate([r, -r])
    # centre by type x seat
    seat = np.r_[np.zeros(len(a)), np.ones(len(b))].astype(int); key = who[i] * 2 + seat; m = np.bincount(key, rr) / np.maximum(np.bincount(key), 1); rr = rr - m[key]
    n = np.bincount(i, minlength=N).astype(float); s1 = np.bincount(i, rr, minlength=N); s2 = np.bincount(i, rr * rr, minlength=N)
    return n, s1, s2
def boot_ratio(A, B): T = A.sum() / B.sum(); e = (A - T * B) / B.mean(); return T, e.std(ddof=1) / len(A) ** .5
print("window (iterations)     games    V total +-95          sd(p)  sigma   S: slope   gain        auc     ceiling gain  share   V left after S +-95 (sd)")
ws = [(0, 100), (100, 300), (300, 600), (600, 900), (900, 1200), (1200, 1500), (1500, 1800), (1800, 1966), (0, 1966)]
from sklearn.linear_model import LogisticRegression
for lo, hi in ws:
    k = (it >= lo) & (it < hi); A, B_, Y = a[k], b[k], y[k]; d = sO[A] - sO[B_]
    lr = LogisticRegression(C=1e8).fit(d[:, None], Y); sl, ic = lr.coef_[0, 0], lr.intercept_[0]; dd = sl * d + ic; ga = gain(dd, Y)
    n, s1, s2 = stats(A, B_, Y); nr, r1, r2 = stats(A, B_, Y, dd); p1 = who == 2
    V, se = boot_ratio((s1**2 - s2)[p1], (n * (n - 1))[p1]); Vr, ser = boot_ratio((r1**2 - r2)[p1], (nr * (nr - 1))[p1])
    # ceiling for P1-P1 games
    pp = (who[A] == 2) & (who[B_] == 2); sg = sigma_of(V); c, cauc, cacc = ceiling(sg * 2**.5)
    print(f"{lo:5d}-{hi:5d}  {k.sum():9d}   {V:.5f}+-{1.96*se:.5f}   {V**.5:.4f} {sg:.3f}   {sl:.3f}   {ga[pp].mean():.4f}+-{1.96*ga[pp].std()/pp.sum()**.5:.4f}  {auc(dd[pp], Y[pp]):.4f}   {c:.4f} (auc {cauc:.3f} acc {cacc:.3f})  {ga[pp].mean()/c:.2f}   {Vr:.5f}+-{1.96*ser:.5f} ({max(Vr,0)**.5:.3f})")
