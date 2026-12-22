#!/usr/bin/env python3
"""Which search rule gets the most out of N playouts? Replays search settings
on `mtg-play bank` output, without playing a game.

usage: bank_rules.py BANK.jsonl... [--kinds 0] [--reps 40] [--boot 400]

At each stored decision the K likeliest moves were played out in the same W
worlds. A rule here is what selfplay/src/search.rs does with a budget of
playouts: draw k moves (Gumbel-top-k, or the likeliest k), halve them in rounds,
score a move by logit + (50 + visits) * cs * q (q in margin units), play the
best. It sees some of the worlds; its choice is scored on the others, played to
the end. Points of win rate per decision against the net's likeliest move, with
95% intervals from resampling games, paired across rules.

"ahead=d" uses the value net's word at the mover's first decision d turns later
instead of the final result. The cost column is the share of a full playout's
decisions such a playout needs, roughly d / (turns left).
"""
import argparse
import math

import numpy as np

from bank_study import PTS, filled, load


def halving(q, logit, gum, sims, k, cs, noise, w):
    """q[move, world], worlds taken in the order w. Candidates are always drawn
    with the noise, as in the search; `noise` keeps it in the comparisons too.
    Returns the move played and the number of worlds used."""
    cand = list(np.argsort(-(logit + gum))[:k])
    base = logit + (gum if noise else 0.0)
    seen = np.zeros(len(logit)); tot = np.zeros(len(logit)); at = 0
    rounds = max(1, math.ceil(math.log2(max(len(cand), 2))))
    for _ in range(rounds):
        per = max(1, sims // (rounds * len(cand)))
        for c in cand:
            tot[c] += q[c, w[at:at + per]].sum(); seen[c] += per
        at += per
        s = np.array([base[c] + (50 + seen.max()) * cs * tot[c] / seen[c] for c in cand])
        cand = [cand[i] for i in np.argsort(-s, kind="stable")[:(len(cand) + 1) // 2]]
        if len(cand) == 1:
            break
    return cand[0], at


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--kinds", default="0")
    ap.add_argument("--reps", type=int, default=40)
    ap.add_argument("--boot", type=int, default=400)
    a = ap.parse_args()
    kinds = {int(x) for x in a.kinds.split(",")}
    roots = [r for r in load(a.files) if r["kind"] in kinds and len(r["z"]) > 1]
    W = roots[0]["z"].shape[1]
    wt = np.array([1 / r["rate"] for r in roots])
    games = sorted({(r["file"], r["game"]) for r in roots}); gi = {g: i for i, g in enumerate(games)}
    grp = np.array([gi[(r["file"], r["game"])] for r in roots])
    fv = [filled(r) for r in roots]
    rules = []
    for ahead in ("end", 2, 4, 6):
        for sims, k in ((8, 2), (16, 4), (32, 4), (48, 6)):
            rules.append((ahead, sims, k, 0.3, False))
    for cs in (0.03, 0.1, 1.0, 10.0):
        rules.append((4, 32, 4, cs, False)); rules.append(("end", 32, 4, cs, False))
    rules += [("end", 32, 4, 0.3, True), (4, 32, 4, 0.3, True)]
    gains = np.zeros((len(rules), len(roots)))
    for i, (r, v) in enumerate(zip(roots, fv)):
        rng = np.random.default_rng(1000 + i)
        logit = np.log(np.maximum(np.array(r["prior"]), 1e-9))
        for _ in range(a.reps):
            w = rng.permutation(W); gum = rng.gumbel(size=len(logit))
            for j, (ahead, sims, k, cs, noise) in enumerate(rules):
                q = r["z"] if ahead == "end" else v[:, :, ahead - 1]
                c, used = halving(q, logit, gum, sims, k, cs, noise, w)
                rest = w[used:]
                gains[j, i] += (r["z"][c, rest].mean() - r["z"][0, rest].mean()) * PTS / a.reps
    rng = np.random.default_rng(0)
    B = [rng.integers(0, len(games), len(games)) for _ in range(a.boot)]

    def mean_ci(x):
        num = np.bincount(grp, x * wt, len(games)); den = np.bincount(grp, wt, len(games))
        bs = [num[b].sum() / max(den[b].sum(), 1e-9) for b in B]
        return num.sum() / den.sum(), 1.96 * np.std(bs)

    ref = gains[rules.index(("end", 32, 4, 0.3, False))]
    print(f"{len(roots)} decisions of kinds {a.kinds} from {len(games)} games, {W} worlds")
    print(f"{'judged by':>10} {'playouts':>8} {'k':>2} {'cs':>5} {'noise':>5} {'points per decision':>20} {'against end/32/4/0.3':>21}")
    for (ahead, sims, k, cs, noise), x in zip(rules, gains):
        m, h = mean_ci(x); d, e = mean_ci(x - ref)
        print(f"{'the end' if ahead == 'end' else f'{ahead} turns':>10} {sims:8d} {k:2d} {cs:5.2f} {'yes' if noise else 'no':>5} {m:+11.2f} ±{h:4.2f} {d:+14.2f} ±{e:4.2f}")


if __name__ == "__main__":
    main()
