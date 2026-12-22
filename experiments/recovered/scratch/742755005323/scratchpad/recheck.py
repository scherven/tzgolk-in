"""One consistent table: every scorer on the cycle-1 label games, as is and rescaled, with intervals."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); nm = [str(x) for x in z["names"]]; who, src, G = z["who"], z["src"], z["games"]; G = G[G[:, 2] != 1]; B = REPO / "mtg/data.nosync/bridge"
use = np.flatnonzero(src >= 1); X = bf(z["deck"][use], z["names"]).astype(np.float32); pos = np.full(len(src), -1); pos[use] = np.arange(len(use))
W_ = {"17Lands": weights_of(json.loads((REPO / "mtg/data.nosync/human/fdn-deck-model.json").read_text()), nm)}
for k, f in (("s0", "s0.json"), ("s-c01", "s-c01.json"), ("last refit", "s-current.json")): W_[k] = weights_of(json.loads((B / f).read_text()), nm)
W_["free"] = np.load(D / "s_ppo.npz")["w"]; W_["pooled"] = np.load(D / "s_pooled.npz")["w"]
def fit1(d, r):
    c = 1.
    for _ in range(25): p = sig(c * d); c += (d * (r - p)).sum() / (d * d * p * (1 - p)).sum()
    return gain(c * d, r), c
for sm, t, tn in ((2, 3, "cycle 1, trained decks (D-D)"), (2, 2, "cycle 1, ordinary decks (P1-P1)"), (1, 2, "cycle 0, ordinary decks (P1-P1)")):
    g = G[(src[G[:, 0]] == sm) & (who[G[:, 0]] == t) & (who[G[:, 1]] == t)]; y = g[:, 2] / 2.; u, inv = np.unique(np.minimum(g[:, 0], g[:, 1]) // 8, return_inverse=True); print(f"{tn}: {len(g)} games"); ref = None
    ci = lambda q: 1.96 * (np.bincount(inv, q - q.mean()) ** 2).sum() ** .5 / len(q)
    Q = {k: (X @ w.astype(np.float32)).astype(float) for k, w in W_.items()}; res = {k: ((s[pos[g[:, 0]]] - s[pos[g[:, 1]]])) for k, s in Q.items()}; ref = fit1(res["last refit"], y)[0]
    for k, d in res.items(): r1 = gain(d, y); r2, c = fit1(d, y); print(f"   {k:11s} as is {r1.mean():.4f}+-{ci(r1):.4f}  rescaled {r2.mean():.4f}+-{ci(r2):.4f} (slope {c:.2f})  vs last refit {(r2-ref).mean():+.4f}+-{ci(r2-ref):.4f}  auc {auc(d, y):.3f}  rms edge {100*np.sqrt(((sig(c*d)-.5)**2).mean()):.1f} points")
