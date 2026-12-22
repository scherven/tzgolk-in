# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/fp.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import sys, json, numpy as np
sys.path.insert(0, "selfplay/train")
from shards import load_iteration
spec = json.load(open("mtg/data.nosync/runs/fdn-play-night1/spec.json"))
b = load_iteration(__import__("pathlib").Path("mtg/data.nosync/critic-study/B"), spec)
obs = b["obs"].astype(np.float32); g = b["game"]
# per dim: share of variance that is between games (game-constant part)
ng = g.max() + 1; cnt = np.bincount(g, minlength=ng)
tot = obs.var(0)
gm = np.stack([np.bincount(g, obs[:, j], ng) / np.maximum(cnt, 1) for j in range(obs.shape[1])], 1)
within = ((obs - gm[g]) ** 2).mean(0)
share = 1 - within / np.maximum(tot, 1e-9)
# unique game-mean patterns of nearly-constant dims
const = np.flatnonzero((tot > 0) & (within < 0.02 * tot))
print("dims:", obs.shape[1], "varying:", int((tot > 0).sum()), "game-constant dims:", const.tolist())
for j in const[:40]:
    print(j, "values", len(np.unique(obs[:, j])), "range", obs[:, j].min(), obs[:, j].max())
keys = {tuple(r) for r in gm[:, const].round(3)}
print("distinct game patterns over constant dims:", len(keys), "of", ng)
# sparse: library (slot 11) multiset at first record of each seat ~ deck
