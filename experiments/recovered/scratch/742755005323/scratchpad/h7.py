"""How should a refit use old evidence? Fit on 141k fresh label games (cycles 0-1) alone, with proper shrinkage, and with
the older evidence as a prior at several weights. Test: 36k real games of the final play net (pods of the final drafter and heuristics)."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
import warnings; warnings.filterwarnings("ignore")
t0 = time.time(); z = np.load(D / "labels.npz"); names = z["names"]; nm = [str(x) for x in names]; src = z["src"]; G = z["games"]; nb = len(nm) - 5; FN = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
bs = src[G[:, 0]]; G = G[G[:, 2] != 1]; bs = src[G[:, 0]]; rng = np.random.default_rng(0)
def sub(g): need = np.unique(g[:, :2]); pos = np.full(len(src), -1); pos[need] = np.arange(len(need)); h = g[:, :3].copy(); h[:, 0] = pos[g[:, 0]]; h[:, 1] = pos[g[:, 1]]; return bf(z["deck"][need], names).astype(np.float32), h
Xn, Gn = sub(G[bs > 0]); ga = np.flatnonzero(bs == 0); ga = rng.choice(ga, 300000, replace=False); Xa, Ga = sub(G[ga]); k = Xn.shape[1]
wa, _, Ha = fit2(Xa, Ga, C=.1, iters=6); Ha = (Ha[:-1, :-1] - np.eye(k) * 10) * (818e3 / 300e3)       # information of the 818k games behind s0
w0 = np.array([0.]); print("old evidence fitted %.0fs" % (time.time() - t0), flush=True)
s0w = np.load(D / "s_official.npz"); from scorer_free import weights_of
WO = {q: weights_of(json.loads((REPO / "mtg/data.nosync/bridge" / f).read_text()), nm) for q, f in (("s0", "s0.json"), ("last refit", "s-current.json"))}; wf = np.load(D / "s_ppo.npz")["w"]
g = np.load(D / "ppo-games.npz"); Xf = bf(np.load(D / "decks0.npy"), names).astype(np.float32); kf = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)); j = rng.choice(kf, 150000, replace=False); d_ = Xf[g["a"][j]] - Xf[g["b"][j]]; p_ = sig(d_ @ wf.astype(np.float32)); Hf = ((d_ * (p_ * (1 - p_)).astype(np.float32)[:, None]).T @ d_).astype(float) * 1006849 / 150000
# test games
XX, A_, B_, Y_, T_ = [], [], [], [], []; o = 0
for f in sorted(FN.glob("pod-*.npz")):
    q = np.load(f, allow_pickle=True); XX.append(q["X"]); A_.append(q["a"] + o); B_.append(q["b"] + o); Y_.append(q["y"]); T_ += ["D" if "pick=" in str(s) else "H" for s in q["lab"]]; o += len(q["X"])
XP, ap, bp, yp, tp = np.concatenate(XX), np.concatenate(A_), np.concatenate(B_), np.concatenate(Y_), np.array(T_); kk = yp != .5; ap, bp, yp = ap[kk], bp[kk], yp[kk]; pod = ap // 8
grp = {"D-D": (tp[ap] == "D") & (tp[bp] == "D"), "D-H": tp[ap] != tp[bp], "H-H": (tp[ap] == "H") & (tp[bp] == "H"), "all": np.ones(len(yp), bool)}
Z = XP[tp == "D"].astype(float); Z -= Z.mean(0)
def fit1(d, r):
    c = 1.
    for _ in range(20): p = sig(c * d); c += (d * (r - p)).sum() / (d * d * p * (1 - p)).sum()
    return gain(c * d, r), c
ref = {}
def show(tag, w, H=None):
    s = (XP @ w.astype(np.float32)).astype(float); line = f"{tag:58s}"
    for t, m in grp.items():
        q, c = fit1(s[ap[m]] - s[bp[m]], yp[m]); u, inv = np.unique(pod[m], return_inverse=True)
        if t not in ref: ref[t] = q
        e = q - ref[t]; mm = np.bincount(inv, e - e.mean()); line += f" {t} {q.mean():.4f} ({1e4*e.mean():+3.0f}+-{1.96e4*(mm**2).sum()**.5/len(e):.0f})"
        if t == "D-D": sl = c
    n_ = "" if H is None else " noise %.4f" % (np.einsum("ij,jk,ik->i", Z, H, Z).mean() ** .5 * .234)
    print(line + f"  slope D-D {sl:.2f}{n_}", flush=True)
def cov(Hd, R): J = np.linalg.inv(Hd + R); return J @ Hd @ J
R0 = np.eye(k) * 10
wn, _, Hn_ = fit2(Xn, Gn, C=.1, iters=5); Hn = Hn_[:-1, :-1] - R0
show("fresh labels only, today's rule (C = 0.1)", wn, cov(Hn, R0))
fr = np.append(Xn[:, :nb].mean(0), np.zeros(k - nb)); se2 = np.diag(np.linalg.inv(Hn_))[:nb]; use = fr[:nb] > .02; m = np.average(wn[:nb][use], weights=fr[:nb][use]); tau2 = np.average((wn[:nb][use] - m) ** 2 - se2[use], weights=fr[:nb][use]); print("   spread of card weights sd %.3f (noise removed), prior sd implied by C = 0.1: 0.316; median se of a card's weight %.3f, 90th percentile %.3f" % (tau2 ** .5, np.median(se2 ** .5), np.quantile(se2 ** .5, .9)))
for t_ in (.1, .05):
    P = np.diag(np.append(np.full(nb, 1 / t_ ** 2 - 10), np.zeros(k - nb))); mu_ = np.append(np.full(nb, m), np.zeros(k - nb)); w, _, H_ = fit2(Xn, Gn, C=.1, iters=5, prior_w=mu_ * (1 / t_ ** 2) / (1 / t_ ** 2 - 10), prior_H=P); show(f"  + shrink each card to the average card, prior sd {t_}", w, cov(Hn, R0 + P))
for al in (.03, .3, 1.): w, _, H_ = fit2(Xn, Gn, C=.1, iters=5, prior_w=wa, prior_H=al * Ha); show(f"  + old label games (gen-a, 818k) as prior, weight {al}", w, cov(Hn + al * Ha, R0) if al == 1. else None)
for al in (.03, .1, .3, 1.): w, _, H_ = fit2(Xn, Gn, C=.1, iters=5, prior_w=wf, prior_H=al * Hf); show(f"  + free games (play training, 1.0M) as prior, weight {al}", w)
w, _, H_ = fit2(Xn, Gn, C=.1, iters=5, prior_w=np.linalg.solve(.3 * Hf + .3 * Ha + 1e-3 * np.eye(k), .3 * Hf @ wf + .3 * Ha @ wa), prior_H=.3 * Hf + .3 * Ha + 1e-3 * np.eye(k)); show("  + both at 0.3", w)
b0 = G[bs > 0][:, 3]; sn = src[G[bs > 0][:, 0]]
for tag, gg in (("cycle 0 labels only (judge i24)", G[bs == 1]), ("gen-a labels, same number (judge gae08)", G[ga[:int((bs == 1).sum())]])):
    X_, G_ = sub(gg); w, _, H_ = fit2(X_, G_, C=.1, iters=5); show(f"{tag}, {len(gg)//1000}k", w)
na = int((bs == 1).sum()); it = g["it"]
for tag, lo, hi in (("play training, iterations 0-200", 0, 200), ("play training, iterations 200-600", 200, 600), ("play training, iterations 1600-1966", 1600, 1966)):
    kk_ = kf[(it[kf] >= lo) & (it[kf] < hi)]; kk_ = rng.choice(kk_, na, replace=False); w, _, H_ = fit2(Xf, np.column_stack([g["a"][kk_], g["b"][kk_], 2 * (g["s0"][kk_] > 0)]).astype(int), C=.1, iters=5); show(f"{tag}, {na//1000}k", w)
show("free games only", wf); show("s0 (run)", WO["s0"]); show("last refit (run)", WO["last refit"]); print("%.0fs" % (time.time() - t0))
