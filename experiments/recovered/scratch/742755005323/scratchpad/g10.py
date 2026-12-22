"""Do the corrections learned on the old decks help on the trained drafter's decks? (label sets c00, c01)"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); names = z["names"]; who, batch, src = z["who"], z["batch"], z["src"]; GL = z["games"]; ds = DeckStats(GL, who, batch, len(src)); G0 = GL[GL[:, 2] != 1]
c = np.load(D / "corrections.npz"); use = c["use"]; X = bf(z["deck"][use], names); put = lambda v: (lambda a: (a.__setitem__(use, v), a)[1])(np.full(len(src), np.nan))
base = {"free labels": put(X @ np.load(D / "s_ppo.npz")["w"].astype(np.float32)), "pooled": put(X @ np.load(D / "s_pooled.npz")["w"].astype(np.float32)), "s-current": np.load(D / "s_official.npz")["s-current(c09)"].astype(float)}
for sm, sn, t, tn in ((1, "c00", 2, "P1"), (2, "c01", 2, "P1"), (2, "c01", 3, "D")):
    g = G0[(src[G0[:, 0]] == sm) & (who[G0[:, 0]] == t) & (who[G0[:, 1]] == t)]; y = g[:, 2] / 2.; k = (src == sm) & (who == t); print(f"-- {sn} {tn}-{tn}: {len(g)} games")
    for bn, sb in base.items():
        ref = None
        for nm in [None] + [f for f in c.files if f.startswith("L:")]:
            s = sb if nm is None else sb + put(c[nm]) / .234; d = s[g[:, 0]] - s[g[:, 1]]; sl = np.polyfit(d, y - .5, 1)[0] * 4; q = gain(d * sl, y); ref = q if ref is None else ref; e, ci = ncorr(ds, s, k, batch * 8 + who, B=200)
            print(f"   {bn:12s} {'' if nm is None else nm[2:]:32s} gain {q.mean():.4f} (change {(q-ref).mean():+.5f}+-{1.96*(q-ref).std()/len(q)**.5:.5f}) auc {auc(d, y):.4f} r {e[0]:.3f} [{ci[0,0]:.2f},{ci[1,0]:.2f}]")
