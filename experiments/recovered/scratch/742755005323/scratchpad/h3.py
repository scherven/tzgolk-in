"""Each cycle's candidate drafter against the accepted one: what each scorer predicts for the real games of the gate."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from official import model_s
import warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); col = {c: i for i, c in enumerate(nm)}; B = REPO / "mtg/data.nosync/bridge"
wf = np.load(D / "s_ppo.npz")["w"]; wp = np.load(D / "s_pooled.npz")["w"]; wl = np.load(D / "s_ppo_1500_1966.npz")["w"]
real = {("i00650", "P"): .663, ("i01060", "i00650"): .5142, ("i01460", "i01060"): .4998, ("i01860", "i01460"): .4861, ("i02275", "i01860"): .5002, ("i02675", "i02275"): .4957, ("i03080", "i02675"): .5016, ("i03480", "i03080"): .4767, ("i03890", "i03080"): .4591,
        ("i00650", "bot:heuristic"): .7148, ("i03080", "bot:heuristic"): .7229, ("i03890", "bot:heuristic"): .7274, ("P", "bot:heuristic"): .58}
print(f"{'pair':26s} {'real games':>12s} | predicted by: " + "  ".join(f"{k:>14s}" for k in ("s0", "s-c01", "s-current", "free", "free late", "pooled", "17Lands")) + "   S*-margin")
rows = []
for (a, b), rl in real.items():
    f = D / "chase" / f"{a}-vs-{b.replace(':', '_')}.jsonl"
    if not f.exists(): continue
    R = [json.loads(l) for l in open(f)]; M = np.zeros((len(R), len(nm)), np.float32)
    for r, q in enumerate(R):
        for c in q["deck"]: M[r, col[c]] += 1
    arm = np.array([q["arm"] for q in R]) == 1; X = bf(M, nm); sc = np.array([q["score"] for q in R]); deal = np.array([q["deal"] for q in R]); out = []
    for k, s in (("s0", model_s(X, nm, B / "s0.json")[0]), ("s-c01", model_s(X, nm, B / "s-c01.json")[0]), ("s-current", model_s(X, nm, B / "s-current.json")[0]), ("free", X @ wf.astype(np.float32)), ("late", X @ wl.astype(np.float32)), ("pooled", X @ wp.astype(np.float32)), ("17L", model_s(X, nm, REPO / "mtg/data.nosync/human/fdn-deck-model.json")[0])):
        sa, sb = s[arm], s[~arm]; p = np.array([sig(x - sb[::5]).mean() for x in sa])
        # interval over deals (packs)
        dl = deal[arm]; u, inv = np.unique(dl, return_inverse=True); m = np.bincount(inv, p) / np.bincount(inv); out.append((p.mean(), 1.96 * m.std() / len(m) ** .5))
    print(f"{a+' vs '+b:26s} {rl:.4f}+-.015 |               " + "  ".join(f"{p:.3f}+-{c:.3f}" for p, c in out) + f"   {sc[arm].mean()-sc[~arm].mean():+.4f}"); rows.append([rl] + [p for p, _ in out])
R_ = np.array(rows)
if len(R_) > 5:
    k = slice(1, min(len(R_), 9)); print("later cycles only (after the first step): mean real %.4f, mean predicted %s" % (R_[k, 0].mean(), np.round(R_[k, 1:].mean(0), 4)))
