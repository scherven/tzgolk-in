"""Every 20th iteration of the play run: share of its games whose cards all lie in the two decks the deal picks from decks0.jsonl."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from g0 import parse, G
M = decks_matrix(DN / "bridge/decks0.jsonl"); V = np.zeros((len(M), 288), bool); V[:, COL2VOC] = M > 0; n = len(M); bad = []; tot = 0
for it in list(range(0, 1966, 20)) + [1965]:
    f = G / f"i{it:05d}.bin.zst"
    if not f.exists(): bad.append((it, "missing")); continue
    ok = 0; g = parse(f)
    for deal, pol, tag, act, sc in g:
        a, b = pair_of(np.array([deal], np.uint64), n); c = np.unique((act[act >= 64] - 64) // 8); c = c[(c > 0) & (c < 288)]; ok += (V[a[0]] | V[b[0]])[c].all()
    tot += len(g)
    if ok != len(g): bad.append((it, ok, len(g)))
print("iterations checked", len(range(0, 1966, 20)) + 1, "games", tot, "iterations with any mismatch", bad)
