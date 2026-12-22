"""How well does each scorer predict the gates of the bridge run? Same pairs as h3.py plus the tool's own pooled file."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); col = {c: i for i, c in enumerate(nm)}; B = REPO / "mtg/data.nosync/bridge"
real = {("i01060", "i00650"): .5142, ("i01460", "i01060"): .4998, ("i01860", "i01460"): .4861, ("i02275", "i01860"): .5002, ("i02675", "i02275"): .4957, ("i03080", "i02675"): .5016, ("i03480", "i03080"): .4767, ("i03890", "i03080"): .4591}
W = {k: weights_of(json.loads(Path(f).read_text()), nm) for k, f in (("s0", B / "s0.json"), ("s-c01", B / "s-c01.json"), ("last refit", B / "s-current.json"), ("pooled file", D / "s-pooled.json"), ("17Lands", REPO / "mtg/data.nosync/human/fdn-deck-model.json"))}
W["free"] = np.load(D / "s_ppo.npz")["w"]; W["free its 0-350"] = np.load(D / "s_ppo_0_350.npz")["w"]; W["free its 1500-1966"] = np.load(D / "s_ppo_1500_1966.npz")["w"]; P = {k: [] for k in W}; E = {k: [] for k in W}; y = np.array(list(real.values()))
for (a, b) in real:
    R = [json.loads(l) for l in open(D / "chase" / f"{a}-vs-{b}.jsonl")]; M = np.zeros((len(R), len(nm)), np.float32)
    for r, q in enumerate(R):
        for c in q["deck"]: M[r, col[c]] += 1
    arm = np.array([q["arm"] for q in R]) == 1; X = bf(M, nm); deal = np.array([q["deal"] for q in R])[arm]
    for k, w in W.items():
        s = X @ w.astype(np.float32); p = np.array([sig(x - s[~arm][::5]).mean() for x in s[arm]]); u, inv = np.unique(deal, return_inverse=True); m = np.bincount(inv, p) / np.bincount(inv); P[k].append(p.mean()); E[k].append(m.std() / len(m) ** .5)
se = .0154 / 1.96; print("gate games: real", y, "se %.4f; flat 0.5: chi2 %.1f on 8" % (se, (((y - .5) / se) ** 2).sum()))
for k in W:
    p, e = np.array(P[k]), np.array(E[k]); z = (y - p) / np.hypot(se, e); print(f"{k:20s} {np.round(p, 3)}  chi2 {np.sum(z**2):5.1f} on 8   mean error {100*np.mean(p-y):+.2f}+-{196*np.hypot(se, e).mean()/8**.5:.2f} points   correlation {np.corrcoef(p, y)[0,1]:+.2f}   the two rejected: predicted {np.round(p[-2:],3)}")
