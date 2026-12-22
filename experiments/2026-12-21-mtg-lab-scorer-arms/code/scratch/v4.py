"""Value-head deck score vs the scorers on the labelled decks (c00, c01): noise-corrected r with true strength, gain, AUC."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
from sklearn.linear_model import LogisticRegression
z = load(); G = z["games"]; who, batch, src = z["who"], z["batch"], z["src"]; N = len(who); T = ["H", "P", "P1", "D", "D1"]
S = {k: v for k, v in np.load(D / "s_official.npz").items()}
q = np.load(D / "s_additive_oof.npz"); S["refit-oof"] = q["s"]
for tag in sys.argv[1:] or ["c08"]:
    v = np.load(D / f"label-values-{tag}.npz"); a = np.full(N, np.nan); a[v["idx"]] = v["V0"]; S["V0-" + tag] = a; b = np.full(N, np.nan); b[v["idx"]] = v["H"].mean(1); S["Vm-" + tag] = b
    # how much of the 16-hand average is hand noise
    H = v["H"]; w = H.var(1, ddof=1).mean(); tot = H.mean(1).var(); print(tag, "hand sd of V within a deck %.3f, sd over decks of the 16-hand mean %.3f, noise share of its variance %.2f" % (w ** .5, tot ** .5, w / 16 / tot))
ds = DeckStats(G, who, batch, N); ok = src >= 1
print(f"{'set type':10s} {'score':12s}  r(score,true) [95%]        gain+-95 (scale refit, 2-fold)   AUC")
for sm, sn, ts in ((1, "c00", (1, 2)), (2, "c01", (2, 3))):
    for t in ts:
        k = (src == sm) & (who == t)
        g = G[(src[G[:, 0]] == sm) & (who[G[:, 0]] == t) & (who[G[:, 1]] == t)]; g = g[g[:, 2] != 1]; y = (g[:, 2] // 2).astype(float); f = g[:, 3] % 2
        base = None
        for n, s in S.items():
            if np.isnan(s[k]).any(): continue
            e, ci = ncorr(ds, s, k, batch * 8 + who, B=300)
            d = s[g[:, 0]] - s[g[:, 1]]; p = np.zeros(len(y)); cv = np.arange(len(y)) % 2
            for h in (0, 1): p[cv == h] = LogisticRegression(C=1e6).fit(d[cv != h][:, None], y[cv != h]).decision_function(d[cv == h][:, None])
            qg = gain(p, y); print(f"{sn} {T[t]:4s}   {n:14s} {e[0]:.3f} [{ci[0,0]:.3f},{ci[1,0]:.3f}]   {qg.mean():+.4f}+-{1.96*qg.std()/len(qg)**.5:.4f}  {auc(d, y):.4f}   n {len(g)}")
        for c in [("s-current(c09)", "Vm-c08"), ("refit-oof", "Vm-c08"), ("s-c01", "Vm-c08")]:
            x = np.stack([S[j][g[:, 0]] - S[j][g[:, 1]] for j in c], 1); p = np.zeros(len(y)); cv = np.arange(len(y)) % 2
            for h in (0, 1): p[cv == h] = LogisticRegression(C=1e6).fit(x[cv != h], y[cv != h]).decision_function(x[cv == h])
            lr = LogisticRegression(C=1e6).fit(x, y); qg = gain(p, y); print(f"{sn} {T[t]:4s}   {'+'.join(c):30s} gain {qg.mean():+.4f}+-{1.96*qg.std()/len(qg)**.5:.4f} auc {auc(p, y):.4f} coef {np.round(lr.coef_[0], 2)}")
