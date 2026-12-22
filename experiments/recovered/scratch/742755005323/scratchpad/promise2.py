"""Per cycle: mean S* of the self-play pods over the first 8 iterations, iterations 30-50, 100-150 and the last 50 of the pass."""
import json, numpy as np
from pathlib import Path
DN = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync")
L = [json.loads(l) for l in open(DN / "runs/bridge-draft/log.jsonl")]; it = np.array([x["iter"] for x in L]); m = 100 * np.array([x["mean_score"] for x in L]); am = np.array([x["abs_margin"] for x in L]); ev = np.array([x["critic_ev"] for x in L])
b = [0, 655, 1061, 1466, 1866, 2275, 2675, 3081, 3486, 3892]
ev_ = [json.loads(l) for l in open(DN / "runs/bridge/decisions.jsonl")]
print([ (e["cycle"], {k: v for k, v in e.items() if k in ("candidate", "iter", "net", "vs_accepted", "accepted")}) for e in ev_ if e["step"] in ("draft", "gate", "drafts")][:24])
for c in range(9):
    s = (it >= b[c]) & (it < b[c + 1]); x = m[s]; se = x[-50:].std() / 50 ** .5
    print(f"cycle {c}: its {b[c]}-{b[c+1]-1}  first 3 {x[:3].mean():.2f}  4-10 {x[3:10].mean():.2f}  30-50 {x[30:50].mean():.2f}  100-150 {x[100:150].mean():.2f}  last 50 {x[-50:].mean():.2f}+-{1.96*se:.2f}  rise {x[-50:].mean()-x[:3].mean():+.2f}  critic explains {ev[s][-50:].mean():.2f}")
