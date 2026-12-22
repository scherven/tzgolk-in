# recovered verbatim from wingspan/data.nosync/experiments/ppo1-final/analyse.py (final evaluation analysis); never committed; copied by the 2026-12-21 Wingspan backfill
"""Gap analysis (ppo1 i3225 (final, annealed)): our seat's margin vs their net when their net plays only
one group of our decisions. Paired by deal against base (same seeds).
usage: python3 analyse.py  (in data/experiments/ppo1-final)"""
import json, math

def mci(xs):
    n = len(xs)
    if n < 2:
        return float("nan"), float("inf")
    m = sum(xs) / n
    return m, 1.96 * math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1) / n)

def games(path):
    out = {}
    try:
        for l in open(path):
            try:
                g = json.loads(l)
            except json.JSONDecodeError:
                continue
            out[f"{g['seed']}:{g['pair']}:{g['swap']}"] = g["scores"][g["our_seat"]] - g["scores"][1 - g["our_seat"]]
    except FileNotFoundError:
        pass
    return out

desc = {"base": "ours all game (raw policy)", "s32": "ours + MCTS 32 sims", "s200": "ours + MCTS 200 sims", "all": "theirs: whole game (sanity)",
        "setup": "theirs: setup (birds, food, bonus)", "action": "theirs: action choice",
        "play": "theirs: bird/habitat/payment", "gather": "theirs: dice/cards/eggs/powers/discard",
        "eggs": "theirs: egg placement", "powers": "theirs: bird powers + brown offers",
        "r1": "theirs: all of round 1", "r12": "theirs: rounds 1-2", "r123": "theirs: rounds 1-3"}
base = games("base.jsonl")
print(f"{'arm':10s}{'':38s}{'n':>5s}{'margin':>16s}{'gain vs base (paired)':>26s}")
for k, d in desc.items():
    g = games(f"{k}.jsonl")
    if len(g) < 2:
        continue
    m, ci = mci(list(g.values()))
    pk = [x for x in g if x in base]
    gm, gci = mci([g[x] - base[x] for x in pk])
    print(f"{k:10s}{d:38s}{len(g):5d}{m:+9.1f} ±{ci:4.1f}{gm:+15.1f} ±{gci:4.1f}")
