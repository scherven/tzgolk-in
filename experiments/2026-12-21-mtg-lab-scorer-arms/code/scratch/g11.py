"""Game-level table of the richer scorers on decks the fit never saw (play run's games)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
sys.argv = ["g6.py"]
from g6 import *
c = np.load(D / "corrections.npz"); m1 = (fold[a] == 4) & (fold[b] == 4); ba, bb_, yy = a[m1], b[m1], y[m1]; c0 = float(q["c"])
r0 = np.r_[y - .5, .5 - y]; rawm = np.bincount(i, r0, minlength=N) / n; Vraw = rawm[te].var() - (.25 / n[te]).mean(); g0 = None; rng = np.random.default_rng(0)
sg = sigma_of(Vraw); cg, ca, cc_ = ceiling(sg * 2 ** .5); print("test decks", len(te), "true variance %.5f -> ceiling gain %.4f auc %.4f accuracy %.4f" % (Vraw, cg, ca, cc_))
s17 = np.load(D / "s_official.npz")["17L"][hit]; of = np.load(D / "s_official.npz")
for nm_, s_ in [("17Lands scorer (yardstick)", s17), ("s0 (gen-a labels)", of["s0"][hit]), ("s-current (D-era labels)", of["s-current(c09)"][hit]), ("additive, matched", s)] + [(k_[2:], s + c[k_] / .234) for k_ in c.files if k_.startswith("P:")]:
    d_ = s_[ba] - s_[bb_] + c0; sl = np.polyfit(d_, yy - .5, 1)[0] * 4 if nm_[:2] in ("17", "s0", "s-") else 1.0; gq = gain(d_ * sl, yy); g0 = gq if nm_ == "additive, matched" else g0
    f = lambda j: np.cov(s_[j], rawm[j])[0, 1] / (s_[j].std() * max(rawm[j].var() - (.25 / n[j]).mean(), 1e-9) ** .5)
    bs = [f(te[rng.integers(0, len(te), len(te))]) for _ in range(200)]
    print(f"{nm_:32s} gain {gq.mean():.4f}+-{1.96*gq.std()/len(gq)**.5:.4f}" + ("" if g0 is None else f" (vs additive {(gq-g0).mean():+.5f}+-{1.96*(gq-g0).std()/len(gq)**.5:.5f})") + f" auc {auc(d_, yy):.4f}  r {f(te):.3f} [{np.percentile(bs,2.5):.3f},{np.percentile(bs,97.5):.3f}]" + ("" if not nm_.startswith("+") else f"  captures {cap(c['P:'+nm_][te], te)[0]/Vte:.1%}+-{cap(c['P:'+nm_][te], te)[1]/Vte:.1%} of what additive misses"))
print("games", len(yy))
