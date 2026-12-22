# Recovered verbatim from /private/tmp/claude-501/s/206007633408/scratchpad/e2.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import json, sys, numpy as np
from pathlib import Path
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(R / "mtg/tools")); sys.path.insert(0, str(R / "mtg/train"))
from scorer_fit import features, human_s
H = R / "mtg/data.nosync/human"
cards = json.loads((H / "fdn-cards.json").read_text())
fit = json.load(open(sys.argv[1])); hum = json.loads((H / "fdn-deck-model.json").read_text())
J = R / "mtg/data.nosync/mac-program/judge"
sig = lambda x: 1 / (1 + np.exp(-x))
print(f"{'arm':14s} {'ours pred':>9s} {'17L pred':>9s} | real: bot   night1  gae08")
for arm in ["17l-sims8", "17l-sims32", "17l-sims128", "bot-heuristic"]:
    decks = [json.loads(l) for l in open(J / "gae08" / arm / "decks.jsonl")]
    X, names, groups = features(decks, cards)
    preds = []
    for model, scale in ((fit, 1.0), (hum, 0.698)):
        s = human_s(X, names, groups, model) * scale
        a, b = s[0::2], s[1::2]
        preds.append(float(sig(a[:, None] - b[None, :]).mean()))
    real = [json.load(open(J / j / arm / "result.json"))["arm_win"] for j in ("bot", "night1", "gae08")]
    print(f"{arm:14s} {preds[0]:9.3f} {preds[1]:9.3f} |       {real[0]:.3f}  {real[1]:.3f}  {real[2]:.3f}")
