#!/usr/bin/env python3
# Copied verbatim from mtg/tools/combat_choices.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How a play net uses its attack and block options, from self-play shards
(gen_selfplay.py / `mtg-play collect` output; nothing is replayed or played).

usage: python3.12 mtg/tools/combat_choices.py DIR [DIR ...] [--games N] [--json OUT]

DIR holds cNNN/sNN (or sNN) shard folders. Several DIRs are compared side by
side; give the first ones the same decks and seed for a fair comparison.

Per DIR, with 95% intervals over games:
- turns per game (both players' turns), decisions per game;
- attack declarations with 1, 2, 3 and 4+ possible attackers: the share that
  sent nobody, some, everybody; attackers sent per declaration;
- the most attackers any offered option sends short of everybody ("best
  subset offered"): 1 means the engine offers only one creature or all;
- block declarations by the number of attackers faced: the share that blocked
  nothing, once, more than once; the most blocks any offered option makes.

Attackers faced are read from the opponent's attack declaration before the
block; a block after a forced attack (no choice, so not recorded) is left out.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np

KIND_ATTACK, KIND_BLOCK = 1, 2
N_ATTACKERS, N_BLOCKS = 57, 59       # columns of afeat (play.rs action_features)
D_ACT, D_OBS = 72, 448


def load(s):
    r = lambda name, t: np.fromfile(s / name, t)
    nl = r("nlegal.u16", "<u2").astype(np.int64)
    n = len(nl)
    start = np.concatenate([[0], np.cumsum(nl)])
    af = np.memmap(s / "afeat.u8", np.uint8, "r", shape=(start[-1], D_ACT))
    obs = np.memmap(s / "obs.u8", np.uint8, "r", shape=(n, D_OBS))
    return dict(n=n, kind=r("kind.u8", np.uint8), act=r("act.u16", "<u2").astype(np.int64), nl=nl, start=start, af=af,
                turn=np.asarray(obs[:, 0]), game=r("game.u32", "<u4").astype(np.int64), mover=r("mover.u8", np.uint8))


def counts(z, kind, col):
    """Per decision of a kind: how many creatures the chosen option uses, the most any option uses, the most short of that."""
    ix = np.flatnonzero(z["kind"] == kind)
    ch, mx, sub = np.zeros(len(ix), int), np.zeros(len(ix), int), np.zeros(len(ix), int)
    for j, i in enumerate(ix):
        v = np.asarray(z["af"][z["start"][i]:z["start"][i + 1], col]).astype(int)
        ch[j], mx[j] = v[z["act"][i]], v.max()
        w = v[v < v.max()]
        sub[j] = w.max() if len(w) else 0
    return ix, ch, mx, sub


def study(d, max_games):
    shards = sorted({p.parent for p in Path(d).glob("**/kind.u8")})
    if not shards:
        sys.exit(f"{d}: no shards")
    turns, ndec, A, B, g0 = [], [], [], [], 0
    for s in shards:
        if g0 >= max_games:
            break
        z = load(s)
        # games are runs of equal ids; the last turn seen is the game's length
        _, gi = np.unique(z["game"], return_inverse=True)
        ng = gi.max() + 1
        t = np.zeros(ng, int)
        np.maximum.at(t, gi, z["turn"].astype(int))
        turns.append(t)
        ndec.append(np.bincount(gi, minlength=ng))
        ia, ca, ma, sa = counts(z, KIND_ATTACK, N_ATTACKERS)
        A.append(np.c_[gi[ia] + g0, ca, ma, sa])
        ib, cb, mb, _ = counts(z, KIND_BLOCK, N_BLOCKS)
        faced = np.full(len(ib), -1)
        last = {}
        ev = sorted([(i, 0, j) for j, i in enumerate(ia)] + [(i, 1, j) for j, i in enumerate(ib)])
        for i, what, j in ev:
            g = gi[i]
            if what == 0:
                last[g] = (z["mover"][i], z["turn"][i], ca[j])
            elif g in last and last[g][0] != z["mover"][i] and last[g][1] == z["turn"][i]:
                faced[j] = last[g][2]
        B.append(np.c_[gi[ib] + g0, cb, mb, faced])
        g0 += ng
    return np.concatenate(turns), np.concatenate(ndec), np.concatenate(A), np.concatenate(B), g0


def share(hit, game, ng):
    """A ratio over decisions with its 95% interval over games."""
    if not len(hit):
        return float("nan"), float("nan"), 0
    p = hit.mean()
    r = np.bincount(game, hit - p, ng)
    return p, 1.96 * np.sqrt((r ** 2).sum()) / len(hit), len(hit)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dirs", nargs="+")
    ap.add_argument("--games", type=int, default=10**9)
    ap.add_argument("--json")
    a = ap.parse_args()
    out = {}
    for d in a.dirs:
        T, N, A, B, ng = study(d, a.games)
        o = out[d] = {"games": int(ng)}
        f = lambda x: f"{x.mean():.2f} +-{1.96 * x.std() / len(x) ** .5:.2f}"
        o["turns"], o["decisions"] = float(T.mean()), float(N.mean())
        print(f"\n== {d}: {ng} games; turns per game {f(T)}, decisions {f(N)}")
        g, c, m, sub = A.T
        s = share(c, g, ng)
        o["attack_declarations_per_game"], o["attackers_per_declaration"] = len(A) / ng, s[0]
        print(f"  attack declarations with a choice: {len(A) / ng:.2f} a game, {s[0]:.2f} +-{s[1]:.2f} attackers each; "
              f"3+ possible attackers in {100 * (m >= 3).mean():.0f}%")
        for lo, hi, t in ((1, 1, "1"), (2, 2, "2"), (3, 3, "3"), (4, 99, "4+")):
            k = (m >= lo) & (m <= hi)
            r = [share(v[k].astype(float), g[k], ng) for v in ((c == 0), (c > 0) & (c < m), (c == m) & (m > 0))]
            o[f"attack_{t}"] = [x[0] for x in r] + [r[0][2]]
            print(f"    {t:>2s} possible ({k.sum():6d}): nobody {100 * r[0][0]:4.1f} +-{100 * r[0][1]:.1f}%  some {100 * r[1][0]:4.1f} +-{100 * r[1][1]:.1f}%  "
                  f"everybody {100 * r[2][0]:4.1f} +-{100 * r[2][1]:.1f}%  best subset offered {sub[k].max() if k.any() else 0}")
        g, c, m, fc = B.T
        print(f"  block declarations with a choice: {len(B) / ng:.2f} a game; most blocks offered {m.max() if len(m) else 0}")
        for lo, hi, t in ((1, 1, "1"), (2, 2, "2"), (3, 99, "3+")):
            k = (fc >= lo) & (fc <= hi)
            r = [share(v[k].astype(float), g[k], ng) for v in ((c == 0), (c == 1), (c > 1))]
            o[f"block_{t}"] = [x[0] for x in r] + [r[0][2]]
            print(f"    facing {t:>2s} ({k.sum():6d}): no block {100 * r[0][0]:4.1f} +-{100 * r[0][1]:.1f}%  one {100 * r[1][0]:4.1f} +-{100 * r[1][1]:.1f}%  more {100 * r[2][0]:4.1f}%")
    if a.json:
        Path(a.json).write_text(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
