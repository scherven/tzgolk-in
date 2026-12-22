"""What does the additive scorer miss? Deck-level regression of its residual (30,000 decks, ~105 games each), held out by deck."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, ext_features as xf
from scipy.linalg import cho_factor, cho_solve
import warnings; warnings.filterwarnings("ignore")
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy"); hit = np.load(D / "decks0-in-gena.npy"); z = np.load(D / "labels.npz")
who = z["who"][hit]; names = z["names"]; X = bf(M, names); XE = xf(M, names); N = len(M)
k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)
a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0).astype(float)
fold = np.random.default_rng(1).permutation(N) % 5
q = np.load(D / "s_ppo.npz"); s = X @ q["w"].astype(np.float32); e = y - sig(s[a] - s[b] + float(q["c"]))
i = np.r_[a, b]; r = np.r_[e, -e]
key = who[i] * 2 + np.r_[np.zeros(len(e)), np.ones(len(e))].astype(int)
m = np.bincount(key, r) / np.bincount(key); r = r - m[key]
n = np.bincount(i, minlength=N).astype(float); rb = np.bincount(i, r, minlength=N) / n
nv = (np.bincount(i, r * r, minlength=N) - n * rb**2) / (n - 1) / n     # noise variance of each deck's mean residual
print("decks", N, "games per deck %.0f" % n.mean(), "var of residual mean %.5f noise %.5f true %.5f" % (rb.var(), nv.mean(), rb.var() - nv.mean()))
tr, va, te = np.flatnonzero(fold < 3), np.flatnonzero(fold == 3), np.flatnonzero(fold == 4); trva = np.r_[tr, va]
Vte = (rb[te]**2 - nv[te]).mean(); print("test-deck V left after the additive scorer %.5f" % Vte)


def cap(p, idx):
    c = 2 * rb[idx] * p - p * p; return c.mean(), 1.96 * c.std() / len(c) ** .5


def report(nm, p):
    c, ci = cap(p, te); print(f"{nm:58s} captured {c:.5f}+-{ci:.5f} = {c/Vte:5.1%} of what is left; extra gain about {4*c:+.4f} nats", flush=True)


E64 = np.fromfile(REPO / "mtg/data.nosync/runs/bridge-play/entities.f32", np.float32).reshape(288, -1)
voc = {c: j + 1 for j, c in enumerate(sorted(str(x) for x in names))}
ent = E64[[voc[str(x)] for x in names]]; ent = ent[:, ent.std(0) > 0]; ent = (ent - ent.mean(0)) / ent.std(0)
U, Sv, _ = np.linalg.svd(ent, full_matrices=False); emb = (U[:, :64] * Sv[:64]).astype(np.float32); emb /= emb.std()
F = M.astype(np.float32)


def std(A):
    mu = A[trva].mean(0); sd = A[trva].std(0) + 1e-6; return ((A - mu) / sd).astype(np.float32)


Zext = std(XE[:, XE[trva].sum(0) > 30]); Zemb = std(F @ emb)
mu = F[trva].mean(0); Zc = ((F - mu) / np.sqrt(F[trva].var(0) + .02)).astype(np.float32)


def ridge(Z, nm):
    best = None; A = Z[tr].T @ Z[tr]; c = Z[tr].T @ rb[tr].astype(np.float32)
    for lam in (3e2, 1e3, 3e3, 1e4, 3e4, 1e5):
        w = np.linalg.solve(A + lam * np.eye(len(A)), c); v = cap(Z[va] @ w, va)[0]
        if best is None or v > best[0]:
            best = (v, lam)
    A = Z[trva].T @ Z[trva]; w = np.linalg.solve(A + best[1] * np.eye(len(A)), Z[trva].T @ rb[trva])
    report(f"{nm} (ridge {best[1]:.0f})", Z[te] @ w); return Z @ w


def krr(K, nm, ntr=9000, nfull=15000):
    """kernel ridge; K(i, j) takes index arrays"""
    itr = tr[:ntr]; Ktt = K(itr, itr); Kvt = K(va, itr); t = float(np.trace(Ktt)) / len(itr); best = None
    for lam in (1, 3, 10, 30, 100, 300):
        A = Ktt.copy(); A[np.diag_indices(len(A))] += lam * t
        al = cho_solve(cho_factor(A, overwrite_a=True, check_finite=False), rb[itr].astype(np.float32), check_finite=False); v = cap(Kvt @ al, va)[0]
        if best is None or v > best[0]:
            best = (v, lam)
    del Ktt, Kvt
    ia = trva[:nfull]; Kt = K(ia, ia); Kt[np.diag_indices(len(Kt))] += best[1] * t
    al = cho_solve(cho_factor(Kt, overwrite_a=True, check_finite=False), rb[ia].astype(np.float32), check_finite=False)
    report(f"{nm} (lam {best[1]}, val {best[0]:.5f})", K(te, ia) @ al)


which = sys.argv[1:]
if "ext" in which:
    pe = ridge(Zext, "curve / land / colour bins")
if "emb" in which:
    ridge(Zemb, "sum of rules vectors (linear)"); ridge(np.concatenate([Zext, Zemb], 1), "bins + rules vectors")
if "pair" in which:
    krr(lambda i, j: (Zc[i] @ Zc[j].T / Zc.shape[1]) ** 2, "all card pairs (quadratic kernel)")
if "epair" in which:
    krr(lambda i, j: (Zemb[i] @ Zemb[j].T / 64) ** 2, "pairs of rules vectors (quadratic kernel)")
if "rbf" in which:
    Zz = np.concatenate([Zext / Zext.shape[1] ** .5, Zemb / 8], 1); nn = (Zz * Zz).sum(1)
    krr(lambda i, j: np.exp(-(nn[i][:, None] + nn[j][None] - 2 * Zz[i] @ Zz[j].T) / 4), "RBF on bins + rules vectors")
