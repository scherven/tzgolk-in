#!/usr/bin/env python3
"""What could search gain, and how noisy is it? Reads `mtg-play bank` output.

usage: bank_study.py BANK.jsonl... [--kinds 0=priority,1=attack,...] [--boot 400]

A root is one decision with up to K moves, each played out in the same W
sampled worlds (selfplay/src/bank.rs). The margin z is own score minus the
opponent's: +2 for a win and -2 for a loss in MTG, so a gap of 0.04 is one point
of win rate (PTS; until 2026-12-21 21:35 this read 0.02, which doubled every gain).

Everything that picks a move and then scores it does so on different worlds
(cross-fitting: pick on some worlds, score on the others), because the best of
K noisy means is biased upwards. Printed per decision kind, weighted by how
often each kind was sampled (1/rate):

1. spread: how much moves really differ (variance between moves with the noise
   taken out), noise per world of a difference, and the worlds needed to tell
   the moves apart;
2. gain: win rate gained at this decision by picking the best move of the K
   with n worlds, for n = 2..W/2, against the net's likeliest move and against
   the move sampled for the game;
3. truncation: the same when the playout stops at the mover's d-th next turn
   and the value net scores it, with the share of the playout's decisions saved;
4. blends of truncated value and final result.
"""
import argparse
import json
import math

import numpy as np


PTS = 25  # points of win rate per unit of margin


def load(paths):
    roots = []
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            if "z" in r:
                r["z"] = np.array(r["z"], dtype=np.float32)
                r["n"] = np.array(r["n"], dtype=np.float32)
                r["v"] = np.array([[[np.nan if x is None else x for x in h] for h in w] for w in r["v"]], dtype=np.float32)
                r["file"] = p
                roots.append(r)
    return roots


def filled(r):
    """v with the final margin where the game ended before that turn (the
    value at a horizon the playout never reached is its result)."""
    v = r["v"].copy()
    z = r["z"][:, :, None]
    # Null after the last seen turn = the game was over by then. Null before
    # a later seen turn = the mover had no decision that turn: carry back.
    for d in range(v.shape[2] - 2, -1, -1):
        m = np.isnan(v[:, :, d])
        v[:, :, d][m] = v[:, :, d + 1][m]
    m = np.isnan(v)
    v[m] = np.broadcast_to(z, v.shape)[m]
    return v


def cross_gain(score, truth, base, n, rng, reps=8):
    """Pick the move with the best mean `score` on n worlds, score it by
    `truth` on the other worlds, minus move `base` there."""
    k, w = truth.shape
    out = 0.0
    for _ in range(reps):
        p = rng.permutation(w)
        a, b = p[:n], p[n:]
        s = score[:, a].mean(1)
        # Ties go to the likelier move, as in the search.
        j = int(np.argmax(s - 1e-6 * np.arange(k)))
        out += truth[j, b].mean() - truth[base, b].mean()
    return out / reps


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--kinds", default="0=priority,1=attack,2=block,3=target,4=other")
    ap.add_argument("--boot", type=int, default=400)
    ap.add_argument("--json")
    a = ap.parse_args()
    names = dict(x.split("=") for x in a.kinds.split(","))
    roots = load(a.files)
    rng = np.random.default_rng(0)
    if not roots:
        raise SystemExit("no roots yet")
    W = roots[0]["z"].shape[1]
    H = roots[0]["v"].shape[2]
    kinds = sorted({r["kind"] for r in roots})
    print(f"{len(roots)} roots, {W} worlds, up to {max(len(r['z']) for r in roots)} moves; decisions per playout {np.mean([r['n'].mean() for r in roots]):.0f}")

    games = sorted({(r["file"], r["game"]) for r in roots})
    gi = {g: i for i, g in enumerate(games)}
    group = np.array([gi[(r["file"], r["game"])] for r in roots])
    weight = np.array([1.0 / r["rate"] for r in roots])

    def ci(values, mask):
        """Weighted mean and 95% half width, resampling games."""
        v, w, g = np.asarray(values)[mask], weight[mask], group[mask]
        num = np.bincount(g, v * w, len(games))
        den = np.bincount(g, w, len(games))
        m = num.sum() / den.sum()
        bs = []
        for _ in range(a.boot):
            i = rng.integers(0, len(games), len(games))
            if den[i].sum() > 0:
                bs.append(num[i].sum() / den[i].sum())
        return m, 1.96 * float(np.std(bs))

    report = {}
    masks = [("all", np.ones(len(roots), bool))] + [(names.get(str(k), str(k)), np.array([r["kind"] == k for r in roots])) for k in kinds]
    played = np.array([r["played"] is not None for r in roots])

    # 1. Spread and noise.
    rows = []
    for r in roots:
        z = r["z"]
        k = len(z)
        d = z - z.mean(0, keepdims=True)  # shared worlds: compare within a world
        s2 = d.var(1, ddof=1).mean() * k / max(k - 1, 1)  # noise of one world's deviation
        between = z.mean(1).var(ddof=1) if k > 1 else 0.0
        true = between - s2 / W
        raw = z.var(1, ddof=1).mean()
        rows.append((true, s2, raw, k))
    rows = np.array(rows)
    print("\n1. how far apart the moves are (margin units; 0.04 = 1 point of win rate)")
    print(f"{'kind':>10} {'roots':>6} {'share':>6} {'moves':>5} {'real SD':>8} {'noise SD/world':>15} {'raw SD':>7} {'worlds for SNR 1':>17}")
    for nm, m in masks:
        if m.sum() < 5:
            continue
        w = weight[m]
        t = max(float(np.average(rows[m, 0], weights=w)), 0.0)
        s = float(np.average(rows[m, 1], weights=w))
        raw = float(np.average(rows[m, 2], weights=w))
        need = s / t if t > 0 else math.inf
        print(f"{nm:>10} {m.sum():6d} {w.sum() / weight.sum():6.1%} {np.average(rows[m, 3], weights=w):5.1f} {math.sqrt(t):8.3f} {math.sqrt(s):15.3f} {math.sqrt(raw):7.3f} {need:17.0f}")
        report[nm] = {"roots": int(m.sum()), "real_sd": math.sqrt(t), "noise_sd": math.sqrt(s), "worlds_snr1": need}

    # 2. Gain by worlds.
    ns = [n for n in (2, 4, 8, 16, 32, 64) if n <= W // 2]
    gains = {n: np.array([cross_gain(r["z"], r["z"], 0, n, rng) for r in roots]) for n in ns}
    print("\n2. win-rate points gained at one decision by the best of K on n worlds, against the net's likeliest move")
    print(f"{'kind':>10} " + " ".join(f"{'n=' + str(n):>13}" for n in ns) + "   net's likeliest vs the move sampled")
    for nm, m in masks:
        if m.sum() < 5:
            continue
        cells = []
        for n in ns:
            g, h = ci(gains[n] * PTS, m)
            cells.append(f"{g:+6.2f} ±{h:4.2f}")
            report[nm][f"gain_n{n}"] = [g, h]
        mp = m & played
        samp = np.array([r["z"][0].mean() - r["z"][r["played"]].mean() if r["played"] is not None else 0 for r in roots])
        g, h = ci(samp * PTS, mp)
        print(f"{nm:>10} " + " ".join(f"{c:>13}" for c in cells) + f"   {g:+6.2f} ±{h:4.2f}")

    # 3. Truncated playouts with the value net.
    n = min(32, W // 2)
    fv = [filled(r) for r in roots]
    print(f"\n3. the same with n={n} worlds when the playout stops d turns later and the value net scores it")
    print(f"{'kind':>10} " + " ".join(f"{'d=' + str(d + 1):>13}" for d in range(H)) + f" {'to the end':>13}")
    tg = [np.array([cross_gain(v[:, :, d], r["z"], 0, n, rng) for r, v in zip(roots, fv)]) for d in range(H)]
    for nm, m in masks:
        if m.sum() < 5:
            continue
        cells = []
        for d in range(H):
            g, h = ci(tg[d] * PTS, m)
            cells.append(f"{g:+6.2f} ±{h:4.2f}")
            report[nm][f"trunc_d{d + 1}"] = [g, h]
        g, h = ci(gains[n] * PTS, m)
        print(f"{nm:>10} " + " ".join(f"{c:>13}" for c in cells) + f" {f'{g:+6.2f} ±{h:4.2f}':>13}")

    # How good the value net is at judging moves: correlation of a truncated
    # difference (few worlds) with the final difference on other worlds.
    print("\n   noise of one world's estimate of a difference from the likeliest move, SD (and correlation with the true difference)")
    line = []
    for d in list(range(H)) + ["end"]:
        num, xs, ys, ws = [], [], [], []
        for r, v, w in zip(roots, fv, weight):
            s = r["z"] if d == "end" else v[:, :, d]
            half = W // 2
            x = (s[1:] - s[:1])
            num.append((x.var(1, ddof=1).mean() if len(x) else 0.0, w))
            xs += list(x[:, :half].mean(1)); ys += list((r["z"][1:, half:] - r["z"][:1, half:]).mean(1)); ws += [w] * len(x)
        nv = np.array(num)
        xs, ys, ws = map(np.array, (xs, ys, ws))
        mx, my = np.average(xs, weights=ws), np.average(ys, weights=ws)
        cov = np.average((xs - mx) * (ys - my), weights=ws)
        c = cov / math.sqrt(np.average((xs - mx) ** 2, weights=ws) * np.average((ys - my) ** 2, weights=ws))
        slope = cov / np.average((xs - mx) ** 2, weights=ws)
        line.append(f"{'d=' + str(d + 1) if d != 'end' else 'end'}: SD {math.sqrt(np.average(nv[:, 0], weights=nv[:, 1])):.2f} r {c:.2f} slope {slope:.2f}")
    print("   " + "\n   ".join(line))

    # 4. Prior against search: does the prior's gap predict the real gap?
    print("\n4. regret of the net's likeliest move by its probability (points of win rate, best of K on half the worlds)")
    p1 = np.array([r["prior"][0] for r in roots])
    for lo, hi in ((0, 0.4), (0.4, 0.6), (0.6, 0.8), (0.8, 0.95), (0.95, 1.01)):
        m = (p1 >= lo) & (p1 < hi)
        if m.sum() < 5:
            continue
        g, h = ci(gains[ns[-1]] * PTS, m)
        print(f"   {lo:.2f}-{min(hi, 1):.2f}: {weight[m].sum() / weight.sum():6.1%} of decisions, gain {g:+.2f} ±{h:.2f}")
    if a.json:
        json.dump(report, open(a.json, "w"), indent=1)


if __name__ == "__main__":
    main()
