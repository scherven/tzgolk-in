"""Promised gain per refit: how much the mean reward S* of the self-play pods rose from the first iterations under a new scorer to the end of the pass."""
import json, numpy as np
from pathlib import Path
DN = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync")
L = [json.loads(l) for l in open(DN / "runs/bridge-draft/log.jsonl")]; it = np.array([x["iter"] for x in L]); m = np.array([x["mean_score"] for x in L])
# the refits show as jumps: find the largest jumps between the mean of the 5 iterations before and after
j = np.array([np.nan if k < 8 or k > len(m) - 8 else m[k:k + 4].mean() - m[k - 4:k].mean() for k in range(len(m))]); order = []
for k in np.argsort(-np.abs(np.nan_to_num(j))):
    if all(abs(k - q) > 60 for q in order): order.append(k)
    if len(order) >= 12: break
print("jumps:", sorted((int(it[k]), round(float(j[k]) * 100, 2)) for k in order))
for f in (DN / "runs/bridge/decisions.jsonl", DN / "bridge/cycles.jsonl"):
    if f.exists():
        for l in list(open(f))[:3]: print(f.name, l[:900])
