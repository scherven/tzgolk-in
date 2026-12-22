"""What does the luck in S cost a drafter that follows S to the letter? A toy pod draft (8 seats, 3 packs of 14, two-colour decks of 23 spells picked by S)
with the fitted card weights as truth and luck drawn from the scorer's own error matrix (label games of cycles 0-1, scaled to G games).
Seat 0 drafts by the new scorer, seats 1-7 by the one before it (same packs). Prints, per number of games behind each refit: the promised gain over the
drafter before it, the real gain, and the real loss against a drafter with a luck-free S. Two consecutive refits share half their games, as in the run."""
import sys, csv, collections; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
import warnings; warnings.filterwarnings("ignore")
DN = REPO / "mtg/data.nosync"; z = np.load(D / "labels.npz"); nm = [str(x) for x in z["names"]]; nb = len(nm) - 5; cards = nm[:nb]
rar = {r["name"]: r["rarity"] for r in csv.DictReader(open(DN / "17lands/cards.csv")) if r["expansion"] == "FDN"}
land = np.array([bool(CARDS[c]["land"]) for c in cards]); col = np.array([[(CARDS[c]["colors"] >> k) & 1 for k in range(5)] for c in cards], bool)
# error matrix: Hessian of the distinct label games of cycles 0 and 1
G = z["games"]; src = z["src"]; k = src[G[:, 0]] >= 1; G = G[k]; X = bf(z["deck"], nm)[:, :].astype(np.float32); w_, _, H = fit2(X, G[:, :3], C=.1, iters=5); nG = len(G); C0 = np.linalg.inv(H)[:nb, :nb] * nG; print("games behind the error matrix", nG)
w = np.load(D / "s_pooled.npz")["w"][:nb].astype(float); w = np.where(land, -.5, w)          # truth; lands are left out of the toy
inv = np.flatnonzero(src >= 1); used = z["deck"][inv][:, :nb].sum(0); pool_r = {r: np.array([i for i, c in enumerate(cards) if rar.get(c) == r and not land[i] and used[i] > 0]) for r in ("common", "uncommon", "rare", "mythic")}; print({r: len(v) for r, v in pool_r.items()})
sel = ~land & (used > 0); print("card weights: sd of the truth %.3f, luck at 154k games %.3f logits (cards of label decks)" % (w[sel].std(), np.sqrt(np.diag(C0)[sel] / 154000).mean()))
rng = np.random.default_rng(int(sys.argv[1]) if len(sys.argv) > 1 else 0); PAIRS = [(a, b) for a in range(5) for b in range(a + 1, 5)]
OK = np.array([[not np.any(c & ~np.isin(np.arange(5), p)) for c in col] for p in PAIRS]); L_ = np.linalg.cholesky(C0 + 1e-9 * np.eye(nb) * np.trace(C0) / nb)
def packs(n):
    out = np.zeros((n, 3, 8, 14), int); r = lambda q, m: rng.choice(pool_r[q], (n, 3, 8, m)); out[..., :8] = r("common", 8); out[..., 8:12] = r("uncommon", 4); my = rng.random((n, 3, 8, 2)) < .2; out[..., 12:] = np.where(my, r("mythic", 2), r("rare", 2)); com = r("common", 1)[..., 0]; keep = rng.random((n, 3, 8)) < .5; out[..., 13] = np.where(keep, com, out[..., 13]); return out
def draft(pk, S):
    """S: (8, nb) weights per seat; -> pools (n, 8, 42)"""
    n = len(pk); pool = np.full((n, 8, 42), -1); csum = np.zeros((n, 8, 5)); t = 0; sidx = np.arange(8)
    for r in range(3):
        cur = pk[:, r].copy(); d = 1 if r % 2 == 0 else -1
        for q in range(14):
            c = cur; v = S[sidx[None, :, None], np.maximum(c, 0)]; o = np.argsort(-csum, 2)[..., :2]; main = np.zeros((n, 8, 5), bool); np.put_along_axis(main, o, True, 2)
            off = (col[np.maximum(c, 0)] & ~main[:, :, None, :]).any(-1); v = v - off * min(.012 * t, .35); v = np.where(c < 0, -9, v); j = v.argmax(2); pick = np.take_along_axis(c, j[..., None], 2)[..., 0]; pool[:, :, t] = pick
            gain = np.maximum(S[sidx[None, :], pick] + .12, 0); csum += gain[..., None] * col[pick]; np.put_along_axis(cur, j[..., None], -1, 2); cur = np.roll(cur, d, 1); t += 1
    return pool
def build(pool, S, truth):
    """best two-colour 23 by S from pools (n, 42): (its S, its truth)"""
    bs, bt = np.full(len(pool), -99.), np.zeros(len(pool))
    for p in range(10):
        ok = OK[p][pool]; v = np.where(ok, S[pool], -.15); o = np.argsort(-v, 1)[:, :23]; sv = np.take_along_axis(v, o, 1).sum(1); tv = np.take_along_axis(np.where(ok, truth[pool], -.15), o, 1).sum(1); u = sv > bs; bs[u], bt[u] = sv[u], tv[u]
    return bs, bt
PT = 23.4; n = 500; print("games per refit | promised gain | real gain | real loss against a luck-free S   (points; same packs, seat 0; +- 95% over luck draws)")
base = {}
for g in (50e3, 154e3, 300e3, 500e3, 1e6, 2e6):
    rows = []
    for rep in range(24):
        n1, n2, n3 = ((L_ @ rng.standard_normal((nb, 3))) * (2 / g) ** .5).T; old, new = w + (n1 + n2) / 2, w + (n2 + n3) / 2; old[land] = new[land] = -.5; pk = packs(n); S7 = np.tile(old, (8, 1))
        po = draft(pk, S7)[:, 0]; Sa = S7.copy(); Sa[0] = new; pn = draft(pk, Sa)[:, 0]; Sa[0] = w; pt = draft(pk, Sa)[:, 0]
        (so, to), (sn, tn), (_, tt) = build(po, new, w), build(pn, new, w), build(pt, w, w); rows.append([(sn - so).mean(), (tn - to).mean(), (tt - tn).mean()])
    r = PT * np.array(rows); m, s = r.mean(0), 1.96 * r.std(0, ddof=1) / len(r) ** .5; print(f"{g/1e3:8.0f}k   {m[0]:+.2f}+-{s[0]:.2f}   {m[1]:+.2f}+-{s[1]:.2f}   {m[2]:+.2f}+-{s[2]:.2f}", flush=True)
# spread of decks of the toy, for scale
pk = packs(2000); p8 = draft(pk, np.tile(w, (8, 1))); q = np.stack([build(p8[:, s], w, w)[1] for s in range(8)], 1); print("spread of true strength over the toy's decks: %.1f points; mean over the pod %.1f" % (PT * q.std(), PT * q.mean()))
