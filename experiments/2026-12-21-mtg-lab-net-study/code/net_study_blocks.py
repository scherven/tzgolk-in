#!/usr/bin/env python3
# Copied verbatim from mtg/tools/net_study_blocks.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""What it costs the play net that it cannot see WHICH attacker a block is about.

usage: python3.12 mtg/tools/net_study_blocks.py --data DIR [DIR ...] --out OUT.npz
       python3.12 mtg/tools/net_study_blocks.py --report OUT.npz

A block move reaches the net as "this creature blocks", so "X blocks A" and
"X blocks B" have the same features (but for their place in the list) and the
net picks between them blindly, by place. That is a natural experiment: its
choice cannot depend on what A and B are, and the chance of each move is known
(the net's own policy, recomputed here). So the games where the blind pick was
the better fight can be compared with those where it was the worse one.

DIR: self-play chunks of c08 with object lists (mtg/research/bridge2/EXTRAS.md).
For every block decision whose chosen move has look-alikes, OUT keeps each
look-alike's chance, what its fights would do (see `fights`), the result of the
game and c08's own estimate of it. --report then
  1. regresses (result - estimate) on the chosen move's fight numbers minus
     their mean over the look-alikes (weighted by the known chances): the
     effect of the blind pick, free of anything else about the state;
  2. on other games than the regression saw (5 folds), asks what always taking
     the best-scored look-alike would have won: each game where the net took it
     anyway counts 1 / its chance.
Intervals: games resampled whole.
"""
import argparse
import sys
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import net_study as S  # noqa: E402
from net_study_tokens import COL, N_F, load_tokens  # noqa: E402

BLOCK = 2  # kind of a block decision
NAMES = ["attackers killed (P+T)", "blockers lost (P+T)", "damage stopped", "attackers killed (n)", "blockers lost (n)"]


def fights(pairs: np.ndarray, T: np.ndarray) -> np.ndarray:
    """What the fights of one block declaration would do, from the printed
    state of the creatures: no tricks, no other abilities."""
    out = np.zeros(len(NAMES))
    P, Q, D, A, B = COL["power"], COL["tough"], COL["damage"], COL["kwa"], COL["kwb"]
    for a in np.unique(pairs[:, 1]):
        if a < 0:
            continue
        att, bl = T[a], T[pairs[pairs[:, 1] == a, 0]]
        first = lambda x: bool(x[A] & 6)  # first or double strike
        need = lambda x: 10 ** 6 if x[B] & 32 else max(1, int(x[Q]) - int(x[D]))  # damage that kills it
        hits = lambda x: 10 ** 6 if x[A] & 8 and x[P] > 0 else max(0, int(x[P]))  # deathtouch
        hit = max if any(x[A] & 8 for x in bl) else sum
        dies = hit([hits(x) for x in bl]) >= need(att) if len(bl) else False
        left, lost = max(0, int(att[P])), []
        for x in sorted(bl, key=need):
            c = 1 if att[A] & 8 else need(x)
            if left >= c and need(x) < 10 ** 6:
                lost.append(x)
                left -= c
        if first(att) and not any(first(x) for x in bl) and len(lost) == len(bl):
            dies = False
        elif dies and all(first(x) for x in bl) and not first(att):
            lost = []
        stop = max(0, int(att[P])) - (left if att[A] & 64 else 0)  # trample goes through
        out += [dies * (int(att[P]) + int(att[Q])), sum(int(x[P]) + int(x[Q]) for x in lost), stop, dies, len(lost)]
    return out


def collect(dirs: list[Path], out: Path):
    spec, cpu = S.load_spec(), torch.device("cpu")
    net = S.load_net(S.C08, spec, cpu)
    torch.set_num_threads(2)
    K = {k: [] for k in ("game", "resid", "y", "chosen", "n", "p", "x", "turn")}
    seen = blocks = alike = 0
    chunks = [c for d in dirs for c in S.chunk_dirs(d) if (c / "s00/tok.pair.i8").exists()]
    for ci, c in enumerate(chunks):
        g = S.Games([c], spec, cpu, policy=True)
        t = load_tokens(g)
        pair, pn, po = t["pair_t"].numpy(), t["pair_n"], t["pair_off_t"].numpy()
        f, off, tn = t["f"].numpy().reshape(-1, N_F), t["off"].numpy(), t["n"]
        rows = np.flatnonzero(g.kind == BLOCK)
        r = torch.from_numpy(rows)
        with torch.no_grad():
            z = S.trunk(net, g.o(r.cpu().numpy()), g.ids[r], "full")
            ids, mask, act, _ = g.actions(rows, r)
            lp = torch.log_softmax(net.policy_logits(z, ids, mask, act), 1).numpy()
            v = 2 * S.to_p(net.value2(torch.relu(net.value1(z))), "mse").numpy() - 1
        assert np.abs(lp[np.arange(len(rows)), g.act[rows]] - g.logp[rows]).max() < 1e-2
        seen += len(g.games)
        blocks += len(rows)
        for i, row in enumerate(rows):
            a, n = g.legal.off[row], g.nlegal[row]
            F = g.afeat.flat[a:a + n].copy()
            F[:, 70:] = 0  # the place in the list
            same = np.flatnonzero((F == F[g.act[row]]).all(1))
            if len(same) < 2:
                continue
            T = f[off[row]:off[row] + tn[row]].astype(np.int64)
            x = np.array([fights(pair[po[a + j]:po[a + j] + pn[a + j]], T) for j in same])
            alike += 1
            if (x == x[0]).all():
                continue
            p = np.exp(lp[i, same] - np.logaddexp.reduce(lp[i, same]))
            K["game"].append(ci * 10 ** 5 + g.game[row]); K["y"].append(g.y[row]); K["resid"].append(g.y[row] - v[i]); K["turn"].append(g.turn[row])
            K["chosen"].append(int(np.flatnonzero(same == g.act[row])[0])); K["n"].append(len(same)); K["p"].append(p); K["x"].append(x)
        print(c.name, seen, "games", blocks, "block decisions,", alike, "with look-alikes,", len(K["n"]), "with different fights", flush=True)
    np.savez(out, games=seen, blocks=blocks, alike=alike, **{k: np.concatenate(v) if k in ("p", "x") else np.array(v) for k, v in K.items()})


def report(f: Path, reps: int = 2000):
    d = dict(np.load(f))
    n, off = d["n"], np.r_[0, np.cumsum(d["n"])]
    first, grp = off[:-1], np.repeat(np.arange(len(n)), n)
    mean = lambda q: np.add.reduceat(d["p"] * q, first)
    xc = d["x"] - np.stack([mean(d["x"][:, k]) for k in range(d["x"].shape[1])], 1)[grp]
    mine = first + d["chosen"]
    X, r = xc[mine], d["resid"]
    ug, gi = np.unique(d["game"], return_inverse=True)
    G = len(ug)
    print(f"{int(d['games'])} games, {int(d['blocks'])} block decisions; {int(d['alike'])} ({d['alike'] / d['blocks']:.1%}) where the chosen move had a look-alike; "
          f"{len(n)} ({len(n) / d['blocks']:.1%}, {len(n) / d['games']:.2f} per game) where the fights differ")
    print(f"mean number of look-alikes {n.mean():.2f}; chance of the chosen one {np.mean(d['p'][mine]):.2f}")
    rng = np.random.default_rng(0)
    W = rng.multinomial(G, np.full(G, 1 / G), size=reps)
    fit = lambda A, b, w: np.linalg.lstsq((A * w[:, None]), b * w, rcond=None)[0]
    beta = fit(X, r, np.ones(len(r)))
    boot = np.array([fit(X, r, np.sqrt(w[gi].astype(float))) for w in W[:500]])
    print("effect on the result (points of win rate per unit), 95%:")
    for k, nm in enumerate(NAMES):
        lo, hi = np.percentile(boot[:, k], [2.5, 97.5]) * 50
        print(f"  {nm:26s} {beta[k] * 50:+.2f} [{lo:+.2f}, {hi:+.2f}]")
    # Off-policy value of taking the best-scored look-alike, scores from other games.
    fold = rng.permutation(G)[gi] % 5
    score = np.zeros(len(xc))
    for k in range(5):
        tr = fold != k
        score[(~tr)[grp]] = xc[(~tr)[grp]] @ fit(X[tr], r[tr], np.ones(tr.sum()))
    top = np.maximum.reduceat(score, first)
    low = np.minimum.reduceat(score, first)
    for nm, hit in (("best-scored", score[mine] >= top - 1e-9), ("worst-scored", score[mine] <= low + 1e-9)):
        lim = top if nm[0] == "b" else low
        pick = np.abs(score - lim[grp]) < 1e-9
        pp = np.add.reduceat(d["p"] * pick, first)
        gain = (hit / pp - 1) * r  # result units -1..1
        s, c = np.bincount(gi, gain, G), np.bincount(gi, minlength=G)
        b = (W @ s) / (W @ c)
        lo, hi = np.percentile(b, [2.5, 97.5]) * 50
        per = len(n) / d["games"] / 2
        print(f"always the {nm} look-alike instead of the blind pick: {gain.mean() * 50:+.2f} points of win rate per such decision [{lo:+.2f}, {hi:+.2f}]; "
              f"x {per:.2f} such decisions per player and game = {gain.mean() * 50 * per:+.2f} points per game [{lo * per:+.2f}, {hi * per:+.2f}]")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", type=Path, nargs="+")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--report", type=Path)
    a = ap.parse_args()
    if a.data:
        collect(a.data, a.out)
    if a.report or a.out:
        report(a.report or a.out)
