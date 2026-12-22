"""Real pod games (phase 0): the final drafter's decks against heuristic decks and each other. What did each scorer promise?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import weights_of
import collections, warnings; warnings.filterwarnings("ignore")
nm = [str(x) for x in np.load(D / "labels.npz")["names"]]; B = REPO / "mtg/data.nosync/bridge"; F = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
W_ = {k: weights_of(json.loads((B / f).read_text()), nm) for k, f in (("s0", "s0.json"), ("s-c01", "s-c01.json"), ("last refit", "s-current.json"))}
W_["free"] = np.load(D / "s_ppo.npz")["w"]; W_["pooled"] = np.load(D / "s_pooled.npz")["w"]
rng = np.random.default_rng(0)
for f in sorted(F.glob("pod-*.npz")):
    z = np.load(f, allow_pickle=True); X, a, b, y, lab = (z[k] for k in ("X", "a", "b", "y", "lab")); short = lambda s: "D" if "pick=" in s else "H"
    t = np.array([short(str(s)) for s in lab]); print("\n", f.name, "decks", dict(collections.Counter(t)), "labels", [str(s)[-60:] for s in np.unique(lab)][:3], "mean cards", X[:, :len(nm) - 5].sum(1).mean().round(1), "feat", X.shape[1], len(W_["s0"]))
    for p, q in (("D", "H"), ("D", "D"), ("H", "H")):
        k = np.flatnonzero(((t[a] == p) & (t[b] == q)) | ((t[a] == q) & (t[b] == p))) if p != q else np.flatnonzero((t[a] == p) & (t[b] == p))
        k = k[y[k] != .5]
        if len(k) < 300: continue
        if p != q: fa = t[a[k]] == p; i, j, r = np.where(fa, a[k], b[k]), np.where(fa, b[k], a[k]), np.where(fa, y[k], 1 - y[k])
        else: i, j, r = a[k], b[k], y[k]
        pod = i // 8; u, inv = np.unique(pod, return_inverse=True)
        def ci(v): m = np.bincount(inv, v - v.mean()); return 1.96 * (m ** 2).sum() ** .5 / len(v)
        line = f"   {p}-{q} n {len(k):5d} real {r.mean():.4f}+-{ci(r):.4f}"
        for n_, w in W_.items():
            d = (X[i] - X[j]) @ w.astype(np.float32); pr = sig(d); g = gain(d, r); line += f" | {n_}: promised {pr.mean():.3f} (real-promised {100*(r-pr).mean():+.1f}+-{100*ci(r-pr):.1f}) gain {g.mean():.4f}"
        print(line)
# all three pod files together: gain on games between two of the final drafter's decks, and D-H
print("\nall pods together")
P = collections.defaultdict(list)
for f in sorted(F.glob("pod-*.npz")):
    z = np.load(f, allow_pickle=True); X, a, b, y, lab = (z[k] for k in ("X", "a", "b", "y", "lab")); t = np.array(["D" if "pick=" in str(s) else "H" for s in lab])
    for p, q in (("D", "H"), ("D", "D"), ("H", "H")):
        k = np.flatnonzero((((t[a] == p) & (t[b] == q)) | ((t[a] == q) & (t[b] == p))) & (y != .5)); fa = t[a[k]] == p; i, j, r = np.where(fa, a[k], b[k]), np.where(fa, b[k], a[k]), np.where(fa, y[k], 1 - y[k])
        P[p + q].append((len(P[p + q]), i // 8, {n_: (X[i] - X[j]) @ w.astype(np.float32) for n_, w in W_.items()}, r))
for t_, v in P.items():
    r = np.concatenate([x[3] for x in v]); g_ = np.concatenate([x[0] * 10**7 + x[1] for x in v]); u, inv = np.unique(g_, return_inverse=True); ds = {n_: np.concatenate([x[2][n_] for x in v]) for n_ in W_}
    def ci(q): m = np.bincount(inv, q - q.mean()); return 1.96 * (m ** 2).sum() ** .5 / len(q)
    base = gain(ds["s0"], r)
    for n_, d in ds.items():
        g = gain(d, r); s1 = d.std(); sl = (d * (r - .5)).mean() / (d * d * .25).mean(); print(f"  {t_} n {len(r)} {n_:10s} promised {sig(d).mean():.4f} real {r.mean():.4f}+-{ci(r):.4f}  gain {g.mean():.4f}+-{ci(g):.4f}  over s0 {(g-base).mean():+.4f}+-{ci(g-base):.4f}  auc {auc(np.r_[d, -d], np.r_[r, 1 - r]):.4f}  rough slope {sl:.2f}  rms edge {np.sqrt(((sig(d)-.5)**2).mean()):.3f}")
