"""Truncated games: the value head's verdict after turn t in place of the result."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from official import model_s
from vlib import pair_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / (sys.argv[1] if len(sys.argv) > 1 else "vals-c08.npz")); M = np.load(D / "current-decks.npy"); n = len(M)
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS)
s = model_s(base_features(M, nm), nm, REPO / "mtg/data.nosync/bridge/s-current.json")[0]
a, b = pair_of(z["deal"], n); y = z["score"]; N = len(y); ds = s[a] - s[b]; ok = y != 0
g, mv, turn, v = z["g"].astype(np.int64), z["mv"].astype(int), z["turn"].astype(int), z["v"]; order = np.arange(len(g))
nd = np.bincount(g, minlength=N); last = np.zeros(N, int); np.maximum.at(last, g, turn)
print("games", N, "decisions per game %.0f" % nd.mean(), "turns: median %.0f, 90%% %.0f" % (np.median(last), np.percentile(last, 90)))
rng = np.random.default_rng(0)
def cc(x): return np.corrcoef(x[ok], ds[ok])[0, 1]
c0 = cc(y); idx = np.flatnonzero(ok)
def ratio_ci(x):
    r = []
    for _ in range(300):
        j = idx[rng.integers(0, len(idx), len(idx))]; r.append((np.corrcoef(x[j], ds[j])[0, 1] / np.corrcoef(y[j], ds[j])[0, 1]) ** 2)
    return np.percentile(r, [2.5, 97.5])
print("raw result: corr with S %.4f, slope %.3f, sd %.3f" % (c0, np.polyfit(ds[ok], y[ok], 1)[0], y[ok].std()))
print("stop after turn   share of games over   decisions played   corr(value,S)  slope(value on S)  corr(value,result)   information per game vs a full game [95%]   per decision")
for t in (0, 1, 2, 4, 6, 8, 10, 12, 14, 16, 20):
    k = np.flatnonzero(turn <= t); key = g[k] * 2 + mv[k]; W_ = np.zeros((N, 2)); W_[g[k], mv[k]] = v[k]   # the last decision up to turn t wins (records are in time order)
    w = (W_[:, 0] - W_[:, 1]) / 2 if t > 0 else W_[:, 0] - W_[:, 1]
    over = last <= t; w = np.where(over, y, w); frac = np.where(over, nd, np.bincount(g[k], minlength=N)).sum() / nd.sum()
    c = cc(w); ci = ratio_ci(w); e = (c / c0) ** 2
    print(f"   {t:3d}              {over.mean():.2f}                {frac:.2f}             {c:.4f}        {np.polyfit(ds[ok], w[ok], 1)[0]:.3f}             {np.corrcoef(w[ok], y[ok])[0,1]:.3f}              x{e:.2f} [{ci[0]:.2f},{ci[1]:.2f}]                 x{e/max(frac,1e-9):.2f}")
