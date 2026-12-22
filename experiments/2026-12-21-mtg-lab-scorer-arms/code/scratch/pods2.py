"""Pod games again: paired differences between scorers, and the true spread of the final drafter's decks (3 games per deck)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig, sigma_of, ceiling
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import weights_of
import collections, warnings; warnings.filterwarnings("ignore")
nm = [str(x) for x in np.load(D / "labels.npz")["names"]]; B = REPO / "mtg/data.nosync/bridge"; F = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
W_ = {k: weights_of(json.loads((B / f).read_text()), nm) for k, f in (("s0", "s0.json"), ("s-c01", "s-c01.json"), ("last refit", "s-current.json"))}
W_["free"] = np.load(D / "s_ppo.npz")["w"]; W_["free, late its"] = np.load(D / "s_ppo_1500_1966.npz")["w"]; W_["pooled"] = np.load(D / "s_pooled.npz")["w"]; W_["17Lands"] = weights_of(json.loads((REPO / "mtg/data.nosync/human/fdn-deck-model.json").read_text()), nm)
XX, A_, B_, Y_, T_ = [], [], [], [], []; o = 0
for f in sorted(F.glob("pod-*.npz")):
    z = np.load(f, allow_pickle=True); XX.append(z["X"]); A_.append(z["a"] + o); B_.append(z["b"] + o); Y_.append(z["y"]); T_ += ["D" if "pick=" in str(s) else "H" for s in z["lab"]]; o += len(z["X"])
X, a, b, y, t = np.concatenate(XX), np.concatenate(A_), np.concatenate(B_), np.concatenate(Y_), np.array(T_); k = y != .5; a, b, y = a[k], b[k], y[k]; pod = np.arange(o) // 8
S = {n: X @ w.astype(np.float32) for n, w in W_.items()}
def cl(inv, q): m = np.bincount(inv, q - q.mean()); return 1.96 * (m ** 2).sum() ** .5 / len(q)
print("paired difference in gain against the last refit (95%, pods as clusters); each scorer first rescaled to its best slope on these games")
for p, q in (("D", "D"), ("D", "H"), ("H", "H")):
    g = np.flatnonzero(((t[a] == p) & (t[b] == q)) | ((t[a] == q) & (t[b] == p))); u, inv = np.unique(pod[a[g]], return_inverse=True); r = y[g]; G_ = {}; raw = {}; sl = {}
    for n, s in S.items():
        d = (s[a[g]] - s[b[g]]).astype(float); c = 1.0
        for _ in range(20): pr = sig(c * d); c += (d * (r - pr)).sum() / (d * d * pr * (1 - pr)).sum()
        G_[n] = gain(c * d, r); raw[n] = gain(d, r); sl[n] = c
    print(f" {p}-{q} n {len(g)}: " + " | ".join(f"{n} {G_[n].mean():.4f} (slope {sl[n]:.2f}) vs last {1e4*(G_[n]-G_['last refit']).mean():+.0f}+-{1e4*cl(inv, G_[n]-G_['last refit']):.0f}e-4, unscaled {1e4*(raw[n]-raw['last refit']).mean():+.0f}+-{1e4*cl(inv, raw[n]-raw['last refit']):.0f}e-4" for n in S))
# true spread: every ordered deck-game, residual on the group mean (file x type x opponent type x seat)
fi = np.repeat(np.arange(len(XX)), [len(x) for x in XX]); i = np.r_[a, b]; j = np.r_[b, a]; r = np.r_[y, 1 - y]; seat = np.repeat([0, 1], len(a)); key = fi[i] * 8 + (t[i] == "D") * 4 + (t[j] == "D") * 2 + seat; m = np.bincount(key, r) / np.maximum(np.bincount(key), 1); e = r - m[key]
for p in ("D", "H"):
    z = (t[i] == p) & (t[j] == p); n = np.bincount(i[z], minlength=o); s1 = np.bincount(i[z], e[z], minlength=o); s2 = np.bincount(i[z], e[z] ** 2, minlength=o); V, se = ratio(s1 ** 2 - s2, (n * (n - 1)).astype(float), pod)
    print(f" true spread, {p} decks against {p} decks: V {V:.5f}+-{1.96*se:.5f} sd {100*max(V,0)**.5:.1f} points; deck pairs-of-games {(n*(n-1)).sum()/2:.0f}")
    if V > 0: print("    ceiling gain %.4f auc %.3f" % ceiling(sigma_of(V) * 2 ** .5)[:2])
    for n_, s in S.items():
        ks = (t == p) & (n > 0); sc = s - np.bincount(fi[ks], s[ks], minlength=len(XX))[fi] / np.maximum(np.bincount(fi[ks], minlength=len(XX)), 1)[fi]; w = n[ks].astype(float); c = (sc[ks] * s1[ks]).sum() / w.sum(); v = (w * sc[ks] ** 2).sum() / w.sum(); print(f"      {n_:16s} explains {c*c/v:.5f} of the variance ({c*c/v/max(V,1e-9):.2f} of V), slope {c/v:.3f}, sd of S {v**.5*23.4:.1f} points")
