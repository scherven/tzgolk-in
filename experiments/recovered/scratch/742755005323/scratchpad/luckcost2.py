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
PT = 23.4; n = 400; sp = ~land; m0 = w[sel].mean(); S0 = np.diag(np.where(sel, w[sel].var(), 1e-6)); MODE = sys.argv[2] if len(sys.argv) > 2 else "raw"
def shrink(v, g, k=1.0):
    """posterior mean of the weights: prior N(mean card, spread of the truth), error matrix of g games"""
    return m0 + S0 @ np.linalg.solve(S0 + k * C0 / g, v - m0)
print("luck on the toy's decks and what shrinking does | games per refit | raw: promised, real, loss against luck-free | shrunk: promised, real, loss")
for g in (77e3, 154e3, 300e3, 500e3):
    rows = []
    for rep in range(16):
        n1, n2, n3 = ((L_ @ rng.standard_normal((nb, 3))) * (2 / g) ** .5).T; old, new = w + (n1 + n2) / 2, w + (n2 + n3) / 2; pk = packs(n); row = []
        for a, b in ((old, new), (shrink(old, g), shrink(new, g))):
            a, b = a.copy(), b.copy(); a[land] = b[land] = -.5; S7 = np.tile(a, (8, 1)); po = draft(pk, S7)[:, 0]; Sa = S7.copy(); Sa[0] = b; pn = draft(pk, Sa)[:, 0]; Sa[0] = w; pt = draft(pk, Sa)[:, 0]
            (so, to), (sn, tn), (_, tt) = build(po, b, w), build(pn, b, w), build(pt, w, w); row += [(sn - so).mean(), (tn - to).mean(), (tt - tn).mean()]
        rows.append(row)
    r = PT * np.array(rows); m, s = r.mean(0), 1.96 * r.std(0, ddof=1) / len(r) ** .5; dd = r[:, 5] - r[:, 2]; print(f"{g/1e3:6.0f}k | " + "  ".join(f"{x:+.2f}+-{y:.2f}" for x, y in zip(m[:3], s[:3])) + " | " + "  ".join(f"{x:+.2f}+-{y:.2f}" for x, y in zip(m[3:], s[3:])) + f" | loss, shrunk - raw {dd.mean():+.2f}+-{1.96*dd.std(ddof=1)/len(dd)**.5:.2f}", flush=True)
# is the toy's luck the size of the real one? spread of e'x over the final drafter's real decks at 154k games
Mr = z["deck"][:1, :nb] * 0; Mf = np.load(D / "deep/arms.npz")["M"][:1152, :nb].astype(float); cov = np.cov(Mf.T, bias=True); print("luck over the final drafter's real decks at 154k games, card part: %.2f points" % (PT * (np.trace(cov @ C0) / 154e3) ** .5))
# spread of decks of the toy, for scale
pk = packs(2000); p8 = draft(pk, np.tile(w, (8, 1))); q = np.stack([build(p8[:, s], w, w)[1] for s in range(8)], 1); print("spread of true strength over the toy's decks: %.1f points; mean over the pod %.1f" % (PT * q.std(), PT * q.mean()))
