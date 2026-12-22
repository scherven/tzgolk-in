"""Estimation noise of each scorer on the trained drafter's decks, by how many distinct games it was fitted on."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); names = z["names"]; nm = [str(x) for x in names]; who, batch, src = z["who"], z["batch"], z["src"]; rng = np.random.default_rng(0)
Mc = np.load(D / "current-decks.npy"); Xc = bf(Mc, names)
def info(X, a, b, w):
    x = X[a] - X[b]; p = sig(x @ w.astype(np.float32)); v = (p * (1 - p)).astype(np.float32); return ((x * v[:, None]).T @ x).astype(float) / len(a)     # per game
def pairs(ids, n):   # random pairs inside each batch
    a, b = [], []
    for t in ids: k = np.asarray(t); a.append(rng.choice(k, n)); b.append(rng.choice(k, n))
    return np.concatenate(a), np.concatenate(b)
W_ = {k: weights_of(json.loads((REPO / "mtg/data.nosync/bridge" / f).read_text()), nm) for k, f in (("s0", "s0.json"), ("s-c01", "s-c01.json"), ("s-current", "s-current.json"))}
blk = np.arange(len(Mc)) // 3200; a, b = pairs([np.flatnonzero(blk == t) for t in range(16) if t % 4 != 3], 8000); Ic = info(Xc, a, b, W_["s-current"])
kg = np.flatnonzero(src == 0); sub = rng.choice(kg, 60000, replace=False); Xg = bf(z["deck"][sub], names); a, b = rng.integers(0, 60000, 100000), rng.integers(0, 60000, 100000); Ig = info(Xg, a, b, W_["s0"])
I = np.eye(len(W_["s0"])) / 0.1
# the decks whose scoring we care about: the final drafter's fresh decks (deep set) and c01's trained decks
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; col = {c: i for i, c in enumerate(nm)}; Md = np.zeros((len(R), len(nm)), np.float32)
for r, q in enumerate(R):
    for c in q["deck"]: Md[r, col[c]] += 1
Xd = bf(Md, names).astype(float); Xd -= Xd.mean(0)
cell = np.array([q["deal"] * 8 + q["seat"] for q in R]); u, inv = np.unique(cell, return_inverse=True); Xw = Xd - (np.stack([np.bincount(inv, Xd[:, j]) for j in range(Xd.shape[1])], 1) / np.bincount(inv)[:, None])[inv]
def noise(A, dup):
    """A: information of the distinct games; dup: each game was given to the solver twice."""
    if dup: J = np.linalg.inv(2 * A + I); S = J @ (4 * A) @ J
    else: J = np.linalg.inv(A + I); S = J @ A @ J
    return [np.einsum("ij,jk,ik->i", X_, S, X_).mean() ** .5 * .234 for X_ in (Xd, Xw)]
print("noise in the predicted win probability of the final drafter's decks (sd): all decks / decks from the same packs")
for t, A, dup in (("s0: gen-a, 818k games", 818e3 * Ig, False), ("s-c01: gen-a + c00, 767k", 767e3 * Ig, False), ("s-c02.. s-c09: last two cycles, 154k", 154e3 * Ic, False), ("same, if the duplicate compute made new games (307k)", 307e3 * Ic, False),
                  ("all nine cycles kept (690k)", 690e3 * Ic, False), ("two cycles + play layer's own games (304k)", (154e3 + 150e3) * Ic, False), ("nine cycles + the play layer's own (2.0M)", 2.0e6 * Ic, False)):
    n_ = noise(A, dup); print(f"   {t:48s} {n_[0]:.4f} / {n_[1]:.4f}")
for k, w in W_.items(): print(k, "sd of S on these decks %.4f / %.4f" % ((Xd @ w).std() * .234, (Xw @ w).std() * .234))
# how much do successive fits disagree on these decks?
wf = np.load(D / "s_ppo.npz")["w"]; W_["free"] = wf; k = list(W_); print("correlation of scorers on the final drafter's decks: all decks | same packs");
for X_ in (Xd, Xw): print(np.round(np.corrcoef(np.stack([X_ @ W_[j] for j in k])), 2).tolist(), k)
