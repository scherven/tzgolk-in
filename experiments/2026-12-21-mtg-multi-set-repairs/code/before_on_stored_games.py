"""On stored self-play games of the old build (no new games): how often a card in the player's own hand is unknown, and
how often the deduced library has the wrong size. 95% intervals over games (ratio of sums)."""
import json, sys
from pathlib import Path
import numpy as np
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(R / "experiments/2026-12-21-mtg-multi-set-repairs/code"))
import check_repairs as cr
L = R / "mtg/data.nosync/lab/perfws/ab/same"


def ratio(x, y):
    x, y = np.array(x, float), np.array(y, float)
    p = x.sum() / y.sum()
    e = x - p * y
    return p, 1.96 * (e @ e * len(x) / (len(x) - 1)) ** 0.5 / y.sum()


out = {}
for s, nets in (("DSK", ("c08-dsk-near", "steps-dsk-near")), ("KTK", ("c08-ktk-near", "steps-ktk-near")), ("FDN", ("i01960", "steps-start"))):
    unknown, hand, wrong, n, with_ = [], [], [], [], 0
    for net in nets:
        for seed in (1, 2, 3):
            r = cr.Records(L / f"{s}-{net}-{seed}-100-old-mtg-play11")
            row = np.repeat(np.arange(len(r.act)), np.diff(r.S))
            slot = r.sp % cr.SLOTS
            count = lambda m: np.bincount(row[m], minlength=len(r.act))
            h, u, lib = count(slot == cr.HAND), count((slot == cr.HAND) & (r.sp < cr.SLOTS)), count(slot == cr.LIBRARY)
            bad = lib != r.obs[:, cr.MY_LIBRARY]
            for g in (g for v in r.games.values() for g in v):
                i = slice(g.start, g.stop)
                unknown.append(u[i].sum()); hand.append(h[i].sum()); wrong.append(bad[i].sum()); n.append(len(g))
    a, b = ratio(unknown, hand), ratio(wrong, n)
    out[s] = {"games": len(n), "decisions": int(np.sum(n)), "own cards in hand, as often as shown": int(np.sum(hand)), "unknown": [round(100 * v, 2) for v in a],
              "library wrong": [round(100 * v, 2) for v in b], "games with a wrong library": round(100 * float(np.mean(np.array(wrong) > 0)), 1)}
    print(s, json.dumps(out[s]))
(R / "experiments/2026-12-21-mtg-multi-set-repairs/results").mkdir(exist_ok=True)
(R / "experiments/2026-12-21-mtg-multi-set-repairs/results/before-on-stored-games.json").write_text(json.dumps(out, indent=1) + "\n")
