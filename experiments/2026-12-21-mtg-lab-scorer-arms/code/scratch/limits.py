"""Do the human build limits bind? Final drafter's fresh decks at the limits, and real win rates near them (play run's games)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
import collections, warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); land = np.array([bool(CARDS[c]["land"]) for c in nm]); cre = np.array([bool(CARDS[c]["creature"]) for c in nm]) & ~land; mv = np.array([CARDS[c].get("mv", 0) for c in nm])
F = lambda M: {"lands": M[:, land].sum(1), "creatures": M[:, cre].sum(1), "cheap": M[:, ~land & (mv <= 2)].sum(1), "expensive": M[:, ~land & (mv >= 5)].sum(1)}
col = {c: i for i, c in enumerate(nm)}; R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; Md = np.zeros((len(R), len(nm)), int)
for r, q in enumerate(R):
    for c in q["deck"]: Md[r, col[c]] += 1
L = {"lands": (16, 17), "creatures": (10, 19), "cheap": (6, 15), "expensive": (0, 7)}
for k, v in F(Md).items(): print(f"final drafter's decks, {k:10s}", dict(sorted(collections.Counter(v.tolist()).items())), "limits", L[k], "at the lower %.1f%% at the upper %.1f%%" % (100 * (v <= L[k][0]).mean(), 100 * (v >= L[k][1]).mean()))
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy").astype(int); k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0); i = np.r_[g["a"][k], g["b"][k]]; r = np.r_[g["s0"][k] > 0, g["s1"][k] > 0].astype(float); n = np.bincount(i, minlength=len(M)); w = np.bincount(i, r, minlength=len(M)) / n
q = np.load(D / "s_ppo.npz")["w"]; sys.path.insert(0, str(REPO / "mtg/tools")); from scorer_models import base_features as bf
X = bf(M, nm).astype(np.float32); nb = len(nm) - 5; sc = X[:, :nb] @ q[:nb].astype(np.float32)          # card part of the score
for t, v in F(M).items():
    print(f"\nold decks by {t}: count of decks, win rate, and win rate at equal card quality (win rate minus a line in the card score)")
    b = np.polyfit(sc, w, 1); e = w - np.polyval(b, sc) + w.mean()
    print("  " + "  ".join(f"{x}: {(v==x).sum()} {w[v==x].mean():.3f}/{e[v==x].mean():.3f}+-{1.96*e[v==x].std()/(v==x).sum()**.5:.3f}" for x in sorted(set(v.tolist())) if (v == x).sum() >= 60))
