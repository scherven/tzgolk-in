"""Do two scorers fitted on separate halves of the free games judge the run's eight later gates equally well?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); col = {c: i for i, c in enumerate(nm)}
real = {("i01060", "i00650"): .5142, ("i01460", "i01060"): .4998, ("i01860", "i01460"): .4861, ("i02275", "i01860"): .5002, ("i02675", "i02275"): .4957, ("i03080", "i02675"): .5016, ("i03480", "i03080"): .4767, ("i03890", "i03080"): .4591}
W = {k: weights_of(json.loads((D / f).read_text()), nm) for k, f in (("half 0", "s-free-half0.json"), ("half 1", "s-free-half1.json"), ("both", "s-free.json"))}; P = {k: [] for k in W}; E = {k: [] for k in W}; y = np.array(list(real.values())); se = .0154 / 1.96
for a, b in real:
    R = [json.loads(l) for l in open(D / "chase" / f"{a}-vs-{b}.jsonl")]; M = np.zeros((len(R), len(nm)), np.float32)
    for r, q in enumerate(R):
        for c in q["deck"]: M[r, col[c]] += 1
    arm = np.array([q["arm"] for q in R]) == 1; X = bf(M, nm); u, inv = np.unique(np.array([q["deal"] for q in R])[arm], return_inverse=True)
    for k, w in W.items(): s = X @ w.astype(np.float32); p = np.array([sig(x - s[~arm][::5]).mean() for x in s[arm]]); m = np.bincount(inv, p) / np.bincount(inv); P[k].append(p.mean()); E[k].append(m.std() / len(m) ** .5)
print("real   ", y)
for k in W: p, e = np.array(P[k]), np.array(E[k]); z = (y - p) / np.hypot(se, e); print(f"{k:7s} {np.round(p, 3)}  chi2 {np.sum(z**2):.1f} on 8  worst {np.abs(z).max():.1f}  corr {np.corrcoef(p, y)[0, 1]:+.2f}")
print("half 0 against half 1: mean absolute difference %.4f" % np.abs(np.array(P["half 0"]) - P["half 1"]).mean())
