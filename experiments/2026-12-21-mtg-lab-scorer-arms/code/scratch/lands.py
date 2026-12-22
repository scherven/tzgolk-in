"""Would an 18th land help the final drafter's decks? Swap the lowest-weight spell for a basic and rescore, with scorers fitted with separate land bins."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
from scorer_free import weights_of
import collections, warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); nb = len(nm) - 5; land = np.array([bool(CARDS[c]["land"]) for c in nm]); col = {c: i for i, c in enumerate(nm)}
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy").astype(int); k = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)); a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0).astype(int)
nl = M[:, land].sum(1); bins = lambda v: np.eye(5, dtype=np.float32)[np.clip(v, 15, 19) - 15]
# finer land bins (15-, 16, 17, 18, 19+) in place of the scorer's four; only games that touch a deck with 18+ lands plus a sample of the others
rng = np.random.default_rng(0); hot = (nl[a] >= 18) | (nl[b] >= 18); s_ = np.r_[np.flatnonzero(hot), rng.choice(np.flatnonzero(~hot), 350000, replace=False)]
X = np.concatenate([bf(M, nm).astype(np.float32)[:, :-4], bins(nl)], 1); w, c, H = fit2(X, np.column_stack([a[s_], b[s_], 2 * y[s_]]), C=.1, iters=6); C = np.linalg.inv(H)[:-1, :-1]
print("games", len(s_), "with a deck of 18+ lands", hot.sum(), "| land terms (logits) 15-,16,17,18,19+:", np.round(w[-5:] - w[-4], 3), "se of 18 vs 17 %.3f, 17 vs 16 %.3f" % ((C[-2, -2] + C[-3, -3] - 2 * C[-2, -3]) ** .5, (C[-4, -4] + C[-3, -3] - 2 * C[-4, -3]) ** .5))
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; Md = np.zeros((len(R), len(nm)), int)
for r, q in enumerate(R):
    for x in q["deck"]: Md[r, col[x]] += 1
nd = Md[:, land].sum(1); f = lambda m: np.concatenate([bf(m, nm).astype(np.float32)[:, :-4], bins(m[:, land].sum(1))], 1)
def swap(m, wc):                                   # best single swap: a spell out, the deck's main basic in
    X0 = f(m); s0 = X0 @ wc; best = np.full(len(m), -9.); who = np.zeros(len(m), int); bas = m[:, nb:].argmax(1) + nb; feats = [None] * len(m)
    for j in np.flatnonzero(~land):
        h = np.flatnonzero(m[:, j] > 0)
        if len(h) == 0: continue
        m2 = m[h].copy(); m2[:, j] -= 1; m2[np.arange(len(h)), bas[h]] += 1; d = f(m2) @ wc - s0[h]; u = d > best[h]; best[h[u]] = d[u]; who[h[u]] = j
    m2 = m.copy(); m2[np.arange(len(m)), who] -= 1; m2[np.arange(len(m)), bas] += 1; return best, f(m2) - X0, who
for n0 in (16, 17):
    h = np.flatnonzero(nd == n0); d, dx, who = swap(Md[h], w.astype(np.float32)); mu = dx.mean(0); se = (mu @ C @ mu) ** .5
    print(f"decks with {n0} lands ({len(h)}): best swap of a spell for land number {n0+1}: {23.4*d.mean():+.2f}+-{1.96*23.4*se:.2f} points on average; better for {100*(d>0).mean():.0f}% of the decks; spells cut most: {collections.Counter(nm[j] for j in who).most_common(5)}")
    # and the other way: a land out, no spell to add is known (the pool is not used here)
print("old decks: with 18 lands", (nl == 18).sum(), "19", (nl == 19).sum(), "games per deck", round(2 * len(k) / len(M)))
