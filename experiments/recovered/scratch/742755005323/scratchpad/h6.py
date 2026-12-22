"""Mean deck strength by drafter under each scorer (whole decks, shape terms included)."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); nm = [str(x) for x in z["names"]]; who, src = z["who"], z["src"]; B = REPO / "mtg/data.nosync/bridge"
W_ = {"s0": weights_of(json.loads((B / "s0.json").read_text()), nm), "s-c01": weights_of(json.loads((B / "s-c01.json").read_text()), nm), "s-current": weights_of(json.loads((B / "s-current.json").read_text()), nm), "free": np.load(D / "s_ppo.npz")["w"], "free early": np.load(D / "s_ppo_0_350.npz")["w"], "free late": np.load(D / "s_ppo_1500_1966.npz")["w"], "pooled": np.load(D / "s_pooled.npz")["w"]}
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; col = {c: i for i, c in enumerate(nm)}; Md = np.zeros((len(R), len(nm)), np.float32)
for r, q in enumerate(R):
    for c in q["deck"]: Md[r, col[c]] += 1
pol = np.array([q["pol"] for q in R]); Mc = np.load(D / "current-decks.npy"); blk = np.arange(len(Mc)) // 3200
S = {"heuristic (gen-a)": z["deck"][(src == 0) & (who == 0)], "pretrained argmax (c00)": z["deck"][(src == 1) & (who == 1)], "pretrained sampled (c00)": z["deck"][(src == 1) & (who == 2)], "cycle-0 drafter (c01)": z["deck"][(src == 2) & (who == 3)],
     "cycle 5-6 drafter, batches D@1|D of cycle 7": Mc[blk == 1], "same, cycle 8": Mc[blk == 9], "final drafter argmax (deep)": Md[pol == "D"], "final drafter sampled (deep)": Md[pol == "D1"]}
base = None; print(f"{'decks':46s} {'n':>6s}  " + "  ".join(f"{k:>11s}" for k in W_) + "    (win probability against the cycle-0 drafter's decks)")
X0 = bf(S["cycle-0 drafter (c01)"], nm)
for k, M in S.items():
    X = bf(M, nm); print(f"{k:46s} {len(M):6d}  " + "  ".join(f"{np.mean([sig((X @ w)[i::7][:400][:, None] - (X0 @ w)[None, ::9]).mean() for i in range(3)]):11.3f}" for w in W_.values()))
