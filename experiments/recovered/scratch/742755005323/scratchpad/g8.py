"""Is there a matchup term? Antisymmetric bilinear features of the two decks on the residual of the additive scorer (play run's games)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, card_arrays
import warnings; warnings.filterwarnings("ignore")
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy"); z = np.load(D / "labels.npz"); names = z["names"]; X = bf(M, names); N = len(M)
k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0); a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0).astype(np.float32)
fold = np.random.default_rng(1).permutation(N) % 5; tr = (fold[a] < 4) & (fold[b] < 4); te = ~tr
q = np.load(D / "s_ppo.npz"); s = X @ q["w"].astype(np.float32); d0 = s[a] - s[b] + float(q["c"]); p = sig(d0); e = y - p
land, cre, mv, col, basic = card_arrays(names); F = M.astype(np.float32); nl = ~land
per = np.stack([F[:, nl & ((col >> j) & 1 == 1)].sum(1) for j in range(5)], 1)
shape = np.stack([(F[:, nl] * mv[nl]).sum(1) / F[:, nl].sum(1), F[:, cre].sum(1), F[:, nl & (mv <= 2)].sum(1), F[:, nl & (mv >= 5)].sum(1), F[:, land].sum(1)], 1)
def std(A): return ((A - A.mean(0)) / (A.std(0) + 1e-6)).astype(np.float32)
Fc = F[:, ~basic]; Fc = (Fc - Fc.mean(0)) / np.sqrt(Fc.var(0) + .02); C = (Fc.T @ Fc / N).astype(float); w_, U = np.linalg.eigh(C); pcs = std(Fc @ U[:, -24:].astype(np.float32))
E64 = np.fromfile(REPO / "mtg/data.nosync/runs/bridge-play/entities.f32", np.float32).reshape(288, -1); voc = {c: j + 1 for j, c in enumerate(sorted(str(x) for x in names))}; ent = E64[[voc[str(x)] for x in names]]; ent = ent[:, ent.std(0) > 0]; ent = (ent - ent.mean(0)) / ent.std(0)
Ue, Sv, _ = np.linalg.svd(ent, full_matrices=False); Z = std(F @ (Ue[:, :20] * Sv[:20]).astype(np.float32))
o = np.argsort(-per, 1, kind="stable"); pair = np.zeros((N, 10), np.float32); idx = {(i, j): n_ for n_, (i, j) in enumerate((i, j) for i in range(5) for j in range(i + 1, 5))}
pair[np.arange(N), [idx[tuple(sorted(x))] for x in o[:, :2]]] = 1
def test(nm, u):
    d = u.shape[1]; iu = np.triu_indices(d, 1); n_f = len(iu[0]); A = np.zeros((n_f, n_f)); c = np.zeros(n_f); I = np.flatnonzero(tr)
    def ph(j): ua, ub = u[a[j]], u[b[j]]; return ua[:, iu[0]] * ub[:, iu[1]] - ub[:, iu[0]] * ua[:, iu[1]]
    for t in range(0, len(I), 100000):
        j = I[t:t + 100000]; x = ph(j); w = (p[j] * (1 - p[j])).astype(np.float32); A += (x * w[:, None]).T @ x; c += x.T @ e[j].astype(np.float32)
    T = np.flatnonzero(te); best = None; h = T[: len(T) // 2]; f = T[len(T) // 2:]
    for lam in (3e3, 1e4, 3e4, 1e5, 3e5):
        w = np.linalg.solve(A + lam * np.eye(n_f), c).astype(np.float32); m = np.concatenate([ph(h[t:t + 100000]) @ w for t in range(0, len(h), 100000)]); v = (gain(d0[h] + m, y[h]) - gain(d0[h], y[h])).mean()
        if best is None or v > best[0]: best = (v, lam, w)
    m = np.concatenate([ph(f[t:t + 100000]) @ best[2] for t in range(0, len(f), 100000)]); q_ = gain(d0[f] + m, y[f]) - gain(d0[f], y[f]); print(f"{nm:46s} {n_f:4d} terms  extra gain on games with an unseen deck {q_.mean():+.6f} +-{1.96*q_.std()/len(q_)**.5:.6f}  (n {len(f)}, lam {best[1]:.0f}, sd of the term {m.std():.3f} logits)", flush=True)
test("colour pair x colour pair", pair); test("curve and shape", std(shape)); test("colours + curve", std(np.concatenate([per, shape], 1))); test("24 main card components", pcs); test("20 components of the rules vectors", Z)
