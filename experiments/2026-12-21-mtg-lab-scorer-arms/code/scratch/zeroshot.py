"""How much of the deck scorer can be guessed for cards it has never seen, from the card table (stats, types, keywords, rules text)?
10-fold over cards: a card's weight is predicted by a ridge fitted on the other cards. Then: deck scores from predicted weights only,
and the learning curve of a real scorer that starts from them."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
import warnings; warnings.filterwarnings("ignore")
t0 = time.time(); nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); nb = len(nm) - 5
q = np.load(D / "s_ppo.npz"); w = q["w"]; M = np.load(D / "decks0.npy"); X = bf(M, nm).astype(np.float32); f = M[:, :nb].astype(float).mean(0); land = np.array([CARDS[c]["land"] for c in nm[:nb]])
E = np.fromfile(REPO / "mtg/data.nosync/runs/bridge-play/entities.f32", np.float32).reshape(288, -1); voc = {c: i + 1 for i, c in enumerate(sorted(nm))}; E = E[[voc[c] for c in nm[:nb]]]; use = np.flatnonzero(~land & (f > .005)); print("cards", len(use))
def std(A): s = A.std(0); A = A[:, s > 1e-6]; return (A - A.mean(0)) / A.std(0)
stats = std(E[use, :40]); text = std(E[use, 40:]); U, Sv, _ = np.linalg.svd(text, full_matrices=False); text = U * Sv / np.sqrt((Sv ** 2).sum() / len(use)) * np.sqrt(40)
yw = w[:nb][use]; fw = f[use]; m = np.average(yw, weights=fw); yw = yw - m; rng = np.random.default_rng(0); fold = rng.permutation(len(use)) % 10
# sampling variance of the weights
g = np.load(D / "ppo-games.npz"); k = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)); j = rng.choice(k, 150000, replace=False); d_ = X[g["a"][j]] - X[g["b"][j]]; p_ = sig(d_ @ w.astype(np.float32)); H = ((d_ * (p_ * (1 - p_)).astype(np.float32)[:, None]).T @ d_).astype(float) * len(k) / len(j) + np.eye(X.shape[1]) * 10; se2 = np.diag(np.linalg.inv(H))[:nb][use]
tot = np.average(yw ** 2, weights=fw); print("spread of card weights sd %.3f logits, of which sampling error %.3f" % (tot ** .5, np.average(se2, weights=fw) ** .5))
def cv(Z, lam):
    out = np.zeros(len(yw)); W_ = np.sqrt(fw / fw.mean())[:, None]
    for h in range(10):
        a, b = fold != h, fold == h; A = Z[a] * W_[a]; mu = np.average(yw[a], weights=fw[a]); K = A @ A.T; al = np.linalg.solve(K + lam * np.eye(a.sum()), (yw[a] - mu) * W_[a][:, 0]); out[b] = mu + Z[b] @ (A.T @ al)
    return out
best = {}; STATS = "stats (mana value, power, toughness, types, keywords, colours)"
for tag, Z in ((STATS, stats), ("rules text", text), ("both", np.concatenate([stats, text], 1))):
    r = [(1 - np.average((yw - cv(Z, l)) ** 2, weights=fw) / tot, l) for l in (30, 100, 300, 1000, 3000, 10000)]; b = max(r); best[tag] = cv(Z, b[1])
    bs = []
    for _ in range(1000):
        i = rng.integers(0, len(yw), len(yw)); bs.append(1 - np.average((yw[i] - best[tag][i]) ** 2, weights=fw[i]) / np.average((yw[i] - np.average(yw[i], weights=fw[i])) ** 2, weights=fw[i]))
    print(f"  weights of unseen cards from {tag}: R2 {b[0]:.2f} [{np.percentile(bs,2.5):.2f},{np.percentile(bs,97.5):.2f}] (ridge {b[1]})")
# deck scores from predicted weights
fd = np.random.default_rng(1).permutation(len(M)) % 5; a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0).astype(float); tt = (fd[a] == 4) & (fd[b] == 4); tr = np.flatnonzero((fd[a] != 4) & (fd[b] != 4))
def fit1(d, r):
    c = 1.
    for _ in range(25): p = sig(c * d); c += (d * (r - p)).sum() / (d * d * p * (1 - p)).sum()
    return gain(c * d, r), c
def show(tag, wv):
    s = (X @ wv.astype(np.float32)).astype(float); q_, c = fit1(s[a[tt]] - s[b[tt]], y[tt]); print(f"  {tag:62s} gain {q_.mean():.4f}+-{1.96*q_.std()/len(q_)**.5:.4f} auc {auc(s[a[tt]]-s[b[tt]], y[tt]):.3f} slope {c:.2f}", flush=True)
def vec(p):
    v = np.zeros(X.shape[1]); v[use] = p + m; return v
print("decks scored by it, on", tt.sum(), "games between held-out decks")
show("fitted scorer (1.0M games)", w); wn = w.copy(); wn[nb:] = 0; show("  its card weights only, no shape terms", wn)
show("guessed weights only (every card unseen)", vec(best["both"])); show("  guessed from stats only", vec(best[STATS]))
crea = np.array([bool(CARDS[c]["creature"]) for c in np.array(nm[:nb])[use]]); show("  creature or not, nothing else", vec(np.where(crea, .025, -.042)))
G = np.column_stack([a, b, 2 * y]).astype(int); print("learning curve: start from nothing / from the guess (prior sd = its own cross-validated error)")
tau2 = np.average((yw - best["both"]) ** 2, weights=fw); P = np.zeros(X.shape[1]); P[use] = 1 / tau2 - 10; pw = np.zeros(X.shape[1]); pw[use] = best["both"] * (1 / tau2) / (1 / tau2 - 10)
P0 = np.zeros(X.shape[1]); P0[use] = 1 / np.average(yw ** 2, weights=fw) - 10
for n in (1000, 3000, 10000, 30000, 100000):
    i_ = tr[rng.permutation(len(tr))[:n]]
    w1, _, _ = fit2(X, G[i_], C=.1, iters=8); show(f"{n} games, from nothing (today's fit)", w1)
    w3, _, _ = fit2(X, G[i_], C=.1, iters=8, prior_w=np.zeros(X.shape[1]), prior_H=np.diag(P0)); show(f"{n} games, shrunk to equal cards", w3)
    w2, _, _ = fit2(X, G[i_], C=.1, iters=8, prior_w=pw, prior_H=np.diag(P)); show(f"{n} games, from the guess", w2)
print("%.0fs" % (time.time() - t0))
