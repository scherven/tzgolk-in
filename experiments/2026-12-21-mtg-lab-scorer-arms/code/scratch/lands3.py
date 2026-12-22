"""Where does the last refit's taste for 16 lands come from?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
import collections
B = REPO / "mtg/data.nosync/bridge"; nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); land = np.array([bool(CARDS[c]["land"]) for c in nm]); z = np.load(D / "labels.npz")
for f in (REPO / "mtg/data.nosync/human/fdn-deck-model.json", B / "s0.json", B / "s-c01.json", B / "s-current.json", D / "s-free.json"):
    m = json.loads(Path(f).read_text())["model"]; w = {g["feature"]: g["w"] for g in m["shape"]}["lands"]; cw = np.array([m["weights"].get(c, 0.0) for c in nm[:-5]])
    print(f"{Path(f).name:22s} land terms relative to 17: 15- {w[0]-w[2]:+.3f}  16 {w[1]-w[2]:+.3f}  18+ {w[3]-w[2]:+.3f}   | median card weight {np.median(cw[~land[:-5]]):+.3f}")
for t, M in (("gen-a decks", z["deck"][z["src"] == 0]), ("cycle 0 decks", z["deck"][z["src"] == 1]), ("cycle 1 decks", z["deck"][z["src"] == 2]), ("cycles 7-8, behind the last refit", np.load(D / "current-decks.npy"))):
    n = M[:, land].sum(1); print(f"{t:36s} decks {len(n):6d}  lands", {int(k): f"{100*v/len(n):.1f}%" for k, v in sorted(collections.Counter(n.tolist()).items())})
