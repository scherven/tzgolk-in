# recovered verbatim from wingspan/data.nosync/experiments/handover/analyse.py (handover analysis); never committed; copied by the 2026-12-21 Wingspan backfill
"""Handover games and the engine-value check.

usage: python3 analyse.py   (in data/experiments/handover)

1. Handover: margin of our seat (vs their net) when their net plays our seat
   for the first R rounds (theirs:R) or ours does (ours:R). base = ours all
   game; theirs-self = their net in both seats.
2. Value check (every *.value.jsonl): our raw net's predicted final score per
   seat against the real final score, by round, by who plays the seat, and by
   the seat's brown-power birds. A negative residual (real - predicted) that
   grows with brown birds = our net undervalues engines.
"""
import collections as C
import glob
import json
import math


def mci(xs):
    n = len(xs)
    if n < 2:
        return (xs[0] if xs else float("nan")), float("inf")
    m = sum(xs) / n
    v = sum((x - m) ** 2 for x in xs) / (n - 1)
    return m, 1.96 * math.sqrt(v / n)


def games(path):
    out = {}
    for l in open(path):
        try:
            g = json.loads(l)
        except json.JSONDecodeError:
            continue
        out[f"{g['seed']}:{g['pair']}:{g['swap']}"] = g
    return out


print("== 1. handover: our seat's margin vs their net (95% CI)\n")
base = games("base.jsonl")
order = ["base", "ours1", "ours2", "ours3", "theirs1", "theirs2", "theirs3"]
desc = {"base": "ours all game", "ours1": "ours r1, theirs r2-4", "ours2": "ours r1-2, theirs r3-4",
        "ours3": "ours r1-3, theirs r4", "theirs1": "theirs r1, ours r2-4", "theirs2": "theirs r1-2, ours r3-4",
        "theirs3": "theirs r1-3, ours r4"}
for n in order:
    try:
        gs = games(f"{n}.jsonl")
    except FileNotFoundError:
        continue
    if len(gs) < 2:
        continue
    ms = [g["scores"][g["our_seat"]] - g["scores"][1 - g["our_seat"]] for g in gs.values()]
    m, ci = mci(ms)
    sc = sum(g["scores"][g["our_seat"]] for g in gs.values()) / len(gs)
    th = sum(g["scores"][1 - g["our_seat"]] for g in gs.values()) / len(gs)
    print(f"  {n:8s} {desc[n]:24s} n={len(ms):3d}  margin {m:+6.1f} ± {ci:4.1f}   our seat {sc:5.1f}  their seat {th:5.1f}")
try:
    ts = games("theirs-self.jsonl")
    sc = [s for g in ts.values() for s in g["scores"]]
    print(f"  theirs-self (their net both seats): mean score {sum(sc) / len(sc):.1f}")
except FileNotFoundError:
    pass

print("\n== 2. value check: our raw net, real final score - predicted (points)\n")
rows = []
for vp in sorted(glob.glob("*.value.jsonl")):
    gs = games(vp.replace(".value.jsonl", ".jsonl"))
    for l in open(vp):
        try:
            r = json.loads(l)
        except json.JSONDecodeError:
            continue  # a line still being written
        if not isinstance(r, dict) or "game" not in r:
            continue
        g = gs.get(r["game"])
        if g is None:
            continue
        os_ = g["our_seat"]
        for q in (0, 1):
            # Who plays seat q at this point: their seat always theirs; our
            # seat follows the row's `theirs` flag only when q is the mover.
            if q != os_:
                side = "theirs"
            elif r["mover"] == q:
                side = "theirs-ctl" if r["theirs"] else "ours"
            else:
                continue  # our seat seen at their move: controller unknown here, skip
            fin = g["scores"][q]
            marg = g["scores"][q] - g["scores"][1 - q]
            rows.append({"file": vp.split(".")[0], "round": r["round"], "side": side,
                         "pred": r["score"][q], "real": fin, "marg": marg,
                         "pred_marg": r["score"][q] - r["score"][1 - q],
                         "v": r["value"][q], "win": 1.0 if marg > 0 else (0.5 if marg == 0 else 0.0),
                         "brown": r["f"][q]["brown"], "birds": r["f"][q]["birds"],
                         "brown_diff": r["f"][q]["brown"] - r["f"][1 - q]["brown"]})

def table(rs, key, label):
    g = C.defaultdict(list)
    for x in rs:
        g[key(x)].append(x)
    print(f"  {label:22s}{'n':>7s}{'score resid':>14s}{'margin resid':>15s}{'pred win':>10s}{'real win':>10s}")
    for k in sorted(g):
        xs = g[k]
        m, ci = mci([x["real"] - x["pred"] for x in xs])
        mm, mci_ = mci([x["marg"] - x["pred_marg"] for x in xs])
        pw = sum(x["v"] for x in xs) / len(xs)
        rw = sum(x["win"] for x in xs) / len(xs)
        print(f"  {str(k):22s}{len(xs):7d}{m:+8.1f} ±{ci:4.1f}{mm:+9.1f} ±{mci_:4.1f}{pw:10.2f}{rw:10.2f}")
    print()

b = [x for x in rows if x["file"] == "base"]
print(" base games, by side and round (positions; CIs ignore within-game correlation)")
table(b, lambda x: (x["side"], x["round"]), "side, round")
print(" base games, rounds 2-4, by side and brown birds on the seat's board")
table([x for x in b if x["round"] >= 1], lambda x: (x["side"], min(x["brown"], 6)), "side, brown birds")
print(" all files, rounds 2-4, by brown-bird lead over the other seat")
table([x for x in rows if x["round"] >= 1], lambda x: max(-4, min(4, x["brown_diff"])), "brown lead")
