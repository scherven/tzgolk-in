# recovered verbatim from wingspan/data.nosync/experiments/r1-ablation/analyse.py (ablation analysis); never committed; copied by the 2026-12-21 Wingspan backfill
"""Round-1 ablation: our seat's margin vs their net when their net plays only
one group of our round-1 decisions. Paired by deal against base (same seeds).
usage: python3 analyse.py  (in data/experiments/r1-ablation)"""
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

desc = {"base": "ours all game", "all": "theirs: all of round 1", "setup": "theirs: setup (birds, food, bonus)",
        "sbirds": "theirs: setup birds kept", "sfood": "theirs: setup food kept", "sbonus": "theirs: setup bonus card",
        "nosetup": "theirs: round-1 turns, not setup", "action": "theirs: round-1 action choice",
        "play": "theirs: round-1 bird/habitat/payment", "gather": "theirs: round-1 dice/cards/eggs/powers",
        "actionall": "theirs: action choice, all game"}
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
