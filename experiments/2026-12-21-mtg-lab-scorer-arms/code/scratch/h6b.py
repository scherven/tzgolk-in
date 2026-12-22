"""Does the formula for the noise of a refit hold? Fit scorers on disjoint label games and measure how far apart they
put the final drafter's decks: sd of the difference / sqrt(2) should equal the formula's noise sd."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
import warnings; warnings.filterwarnings("ignore")
import itertools, time
z = np.load(D / "labels.npz"); names = z["names"]; nm = [str(x) for x in names]; who, batch, src = z["who"], z["batch"], z["src"]; G = z["games"]
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; col = {c: i for i, c in enumerate(nm)}; Md = np.zeros((len(R), len(nm)), np.float32)
for r, q in enumerate(R):
    for c in q["deck"]: Md[r, col[c]] += 1
Xd = bf(Md, names).astype(float); Xd -= Xd.mean(0)
cell = np.array([q["deal"] * 8 + q["seat"] for q in R]); u, inv = np.unique(cell, return_inverse=True); cnt = np.bincount(inv)
Xw = Xd - (np.stack([np.bincount(inv, Xd[:, j]) for j in range(Xd.shape[1])], 1) / cnt[:, None])[inv]
fac = np.sqrt(len(R) / (len(R) - len(u)))      # degrees of freedom of the within-pack spread
def study(tag, sets):
    t0 = time.time(); need = np.unique(np.concatenate([np.r_[G[s, 0], G[s, 1]] for s in sets])); pos = np.full(len(src), -1); pos[need] = np.arange(len(need)); X = bf(z["deck"][need], names).astype(np.float32)
    W_, F = [], []
    for s in sets:
        g = G[s].copy(); g[:, 0] = pos[g[:, 0]]; g[:, 1] = pos[g[:, 1]]; w, c, H = fit2(X, g[:, :3], C=0.1); W_.append(w)
        J = np.linalg.inv(H); A = H - np.diag(np.append(np.full(len(w), 10.), 1e-6)); S = (J @ A @ J)[:-1, :-1]
        F.append([np.einsum("ij,jk,ik->i", x, S, x).mean() ** .5 * .234 for x in (Xd, Xw)])
    dif = np.array([[(((W_[i] - W_[j]) @ x.T) ** 2).mean() ** .5 * .234 / 2 ** .5 for x in (Xd, Xw)] for i, j in itertools.combinations(range(len(sets)), 2)])
    rr = np.array([[np.corrcoef(x @ W_[i], x @ W_[j])[0, 1] for x in (Xd, Xw)] for i, j in itertools.combinations(range(len(sets)), 2)])
    print(f"{tag:46s} {len(sets)} fits of {np.mean([len(s) for s in sets]):.0f} games: formula {np.mean(F, 0)[0]:.4f} / {np.mean(F, 0)[1]*fac:.4f}   measured {dif[:,0].mean():.4f} / {dif[:,1].mean()*fac:.4f} (range within packs {dif[:,1].min()*fac:.4f}-{dif[:,1].max()*fac:.4f})   correlation of two fits {rr[:,0].mean():.2f} / {rr[:,1].mean():.2f}   {time.time()-t0:.0f}s", flush=True)
print("noise sd in predicted win probability on the final drafter's decks: all decks / same packs")
gb = G[:, 3]; bs = src[G[:, 0]]
ga = np.unique(gb[bs == 0]); c0 = np.unique(gb[bs == 1]); c1 = np.unique(gb[bs == 2]); print("batches", len(ga), len(c0), len(c1))
study("gen-a, sets of 12 batches", [np.flatnonzero(np.isin(gb, ga[k * 12:(k + 1) * 12]) & (bs == 0)) for k in range(5)])
study("cycle 0, halves", [np.flatnonzero(np.isin(gb, c0[k::2]) & (bs == 1)) for k in range(2)])
study("cycle 1, single batches", [np.flatnonzero((gb == t) & (bs == 2)) for t in c1])
study("cycle 0, single batches", [np.flatnonzero((gb == t) & (bs == 1)) for t in c0])
