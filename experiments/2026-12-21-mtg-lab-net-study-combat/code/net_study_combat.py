#!/usr/bin/env python3
# Copied verbatim from mtg/tools/net_study_combat.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Which facts about a fight should the play net be given, and which can it work
out from the creatures' bytes? (report: mtg/research/bridge2/04-net-study.md)

usage: python3.12 mtg/tools/net_study_combat.py facts    (cpu: what every attack and block on offer would do)
       python3.12 mtg/tools/net_study_combat.py values   (gpu: win chances before and after each combat, c08's move chances)
       python3.12 mtg/tools/net_study_combat.py fit [--minutes 13] [--only REGEX]   (gpu: the comparison; resumes)
       python3.12 mtg/tools/net_study_combat.py report [--kind block|attack]

Data: c08's self-play with object lists (EXTRAS.md): 20,000 games of
lab/sp-c08 (18,000 to train on) and 3,000 of lab/net-study/hold-c08. The moves
on offer are the engine's short list (no attack, one attacker, everybody; no
block, one blocker on one attacker), so results are about that shorter game.

Question asked of each net: how much does this move change my chance of
winning, from the decision to the first decision after combat damage (or the
result, if the game ends there)? Both chances come from value nets that never
saw the game (net_study.py's a-half0 and a-half1, each on the other half).
That answer has far less luck in it than the game's result, so 5,000 games are
enough to compare inputs. The nets are built like the play net: a trunk reads
the state bytes, each move's features go through the policy head's two layers
and meet the trunk in a product.

Input sets for a move:
  today   the state bytes and the move's features as c08 sees them
  +sum    and how many attackers with how much power (MTG_COMBAT_OBS's bytes)
  +raw    and the bytes of the creatures in the fight: power, toughness,
          damage, keywords, mana value of both sides
  +facts  and what the fight would do (FACTS below)
  +both   and raw and facts
  +GROUP  one group of facts only; +no-GROUP all facts but one group
  @long   six times the training steps; @big 512 wide, 6 blocks (else 256, 2)

Scores on the 5,000 games no net trained on:
  R2      share of the variance of the change explained (all inputs know the state)
  gain    points of win rate per decision if moves were drawn from
          c08's chances x exp(ETA x predicted change), estimated from the moves
          c08 happened to make (weights = new chance / old chance): once with
          the value nets' change (precise), once with the game's result (honest)
"""
import argparse
import json
import os
import re
import signal
import sys
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import net_study as S  # noqa: E402
from net_study_tokens import COL, N_F, load_tokens  # noqa: E402

DIR = S.LAB / "net-study/combat"
KIND = {"attack": 1, "block": 2}
DAMAGE = 8  # index of the damage step among the phases
ETA = 8.0

# ── facts ───────────────────────────────────────────────────────────────────

RAW = ["power", "toughness", "damage", "mana value"] + ["kwa%d" % i for i in range(7)] + ["kwb%d" % i for i in range(7)]
BLOCK_FACTS = {"dies": ["attacker dies", "blocker dies"],
               "worth": ["P+T of attackers killed", "P+T of blockers lost", "mana value killed", "mana value lost"],
               "damage": ["damage stopped", "damage still coming", "life after"],
               "lethal": ["attack is lethal unblocked", "still lethal after this block"]}
ATTACK_FACTS = {"evasion": ["attackers nobody can block", "their power", "attackers somebody can block"],
                "dies": ["attackers a blocker can kill", "attackers a blocker can kill for free", "attackers no blocker survives"],
                "worth": ["P+T that can be killed", "P+T that can be killed for free"],
                "damage": ["power sent", "damage that must get through", "their life after that", "their life if nobody blocks"],
                "lethal": ["lethal unblocked", "lethal whatever they block"],
                "target": ["attackers sent at a planeswalker"],
                "back": ["my untapped creatures left", "their power next turn", "my life after their full attack"]}


def raw(T):
    """[n, 26] object states -> [n, 18] plain numbers."""
    bits = lambda c: (T[:, [COL[c]]] >> np.arange(7)) & 1
    return np.concatenate([T[:, [COL["power"], COL["tough"], COL["damage"], COL["mv"]]], bits("kwa"), bits("kwb")], 1)


def duel(a, b):
    """(a kills b, b kills a) for rows of object states fighting one on one."""
    big = 10 ** 6
    kw = lambda x, bit: (x[:, COL["kwa"]] & bit) > 0
    p = lambda x: np.maximum(x[:, COL["power"]], 0)
    hits = lambda x: np.where(kw(x, 8) & (p(x) > 0), big, p(x))  # deathtouch
    need = lambda x: np.where((x[:, COL["kwb"]] & 32) > 0, big * 10, np.maximum(1, x[:, COL["tough"]] - x[:, COL["damage"]]))
    ab, ba = hits(a) >= need(b), hits(b) >= need(a)
    fa, fb = kw(a, 6), kw(b, 6)  # first or double strike
    return ab & ~(fb & ~fa & ba), ba & ~(fa & ~fb & ab)


def block_facts(T, off, rows, mv_row, pair, pn, po, life):
    """Per move of block decisions: (raw numbers, facts). mv_row = the row of
    each move; pair[po:po+pn] = its (blocker, attacker) objects."""
    M = len(mv_row)
    k = np.repeat(np.arange(M), pn)
    x, y = T[off[mv_row[k]] + pair[:, 0]], T[off[mv_row[k]] + np.maximum(pair[:, 1], 0)]
    ok = pair[:, 1] >= 0
    kill, lose = duel(x, y)
    kill, lose = kill & ok, lose & ok
    # Several blockers on one attacker: their damage adds up; at most as many
    # die as its power reaches (the list has only a few of these, against menace).
    many = np.flatnonzero(pn > 1)
    for m in many:
        s = slice(po[m], po[m] + pn[m])
        for a in np.unique(pair[s, 1]):
            w = np.arange(po[m], po[m] + pn[m])[pair[s, 1] == a]
            if len(w) < 2 or a < 0:
                continue
            need = max(1, y[w[0], COL["tough"]] - y[w[0], COL["damage"]])
            kill[w] = False
            kill[w[0]] = (np.maximum(x[w, COL["power"]], 0).sum() >= need or (x[w, COL["kwa"]] & 8).any()) and not y[w[0], COL["kwb"]] & 32
            left = max(0, y[w[0], COL["power"]])
            for i in w[np.argsort(x[w, COL["tough"]])]:
                n = 1 if y[i, COL["kwa"]] & 8 else max(1, x[i, COL["tough"]] - x[i, COL["damage"]])
                lose[i] = left >= n and not x[i, COL["kwb"]] & 32
                left -= n if lose[i] else 0
    size = lambda z: z[:, COL["power"]] + z[:, COL["tough"]]
    s = lambda v: np.bincount(k, v, M)
    pw = np.maximum(y[:, COL["power"]], 0)
    trample = (y[:, COL["kwa"]] & 64) > 0
    stop = np.where(trample, np.minimum(pw, np.maximum(x[:, COL["tough"]], 0)), pw) * ok
    # the whole attack, from the state
    att = (T[:, COL["attacking"]] > 0) & (T[:, COL["mine"]] == 0)
    obj_row = np.repeat(np.arange(len(off) - 1), np.diff(off))
    power = np.bincount(obj_row[att], np.maximum(T[att, COL["power"]], 0), len(off) - 1)[mv_row]
    count = np.bincount(obj_row[att], minlength=len(off) - 1)[mv_row]
    first = np.full(M, -1)
    first[k[::-1]] = np.arange(len(k))[::-1]
    R = np.zeros((M, 2 * len(RAW)))
    h = first >= 0
    R[h] = np.concatenate([raw(x), raw(y) * ok[:, None]], 1)[first[h]]
    still = power - s(stop)
    f = [s(kill), s(lose), s(kill * size(y)), s(lose * size(x)), s(kill * y[:, COL["mv"]]), s(lose * x[:, COL["mv"]]),
         s(stop), still, life[mv_row] - still, power >= life[mv_row], still >= life[mv_row]]
    return np.stack([count, power], 1), R, np.stack(f, 1).astype(np.float64)


def attack_facts(T, off, rows, mv_row, pair, pn, po, life, their_life):
    M, n_row = len(mv_row), len(off) - 1
    obj_row = np.repeat(np.arange(n_row), np.diff(off))
    cr = (T[:, COL["zone"]] == 1) & ((T[:, COL["types"]] & 1) > 0)
    foe = np.flatnonzero(cr & (T[:, COL["mine"]] == 0) & (T[:, COL["tapped"]] == 0))
    mine = np.flatnonzero(cr & (T[:, COL["mine"]] == 1))
    nf = np.bincount(obj_row[foe], minlength=n_row)
    fo = np.r_[0, np.cumsum(nf)]
    # every creature of mine x every untapped creature of theirs
    r = obj_row[mine]
    c = nf[r]
    a = np.repeat(mine, c)
    b = foe[np.repeat(fo[r], c) + np.arange(c.sum()) - np.repeat(np.cumsum(c) - c, c)]
    kw = lambda i, col, bit: (T[i, COL[col]] & bit) > 0
    can = ~kw(a, "kwa", 1) | kw(b, "kwa", 1) | kw(b, "kwb", 1)  # flying needs flying or reach
    ab, ba = duel(T[a], T[b])
    N = len(T)
    n_can = np.bincount(a[can], minlength=N)
    blockable = n_can >= np.where((T[:, COL["kwb"]] & 4) > 0, 2, 1)  # menace needs two
    die = (np.bincount(a[can & ba], minlength=N) > 0) & blockable
    free = (np.bincount(a[can & ba & ~ab], minlength=N) > 0) & blockable
    wall = (np.bincount(a[can & ~ab], minlength=N) > 0) & blockable  # some blocker would live
    k = np.repeat(np.arange(M), pn)
    x = off[mv_row[k]] + pair[:, 0]
    s = lambda v: np.bincount(k, v, M).astype(np.float64)
    pw, size = np.maximum(T[:, COL["power"]], 0), T[:, COL["power"]] + T[:, COL["tough"]]
    face = pair[:, 1] < 0  # at the player, not at a planeswalker
    sent = s(pw[x] * face)
    # at least (attackers - their untapped creatures) get through: the weakest ones, plus those nobody can block
    must = np.zeros(M)
    for m in np.flatnonzero(pn > 0):
        i = x[po[m]:po[m] + pn[m]]
        w = np.sort(pw[i[blockable[i]]])
        must[m] = (pw[i[~blockable[i]]].sum() + w[:max(0, len(w) - nf[mv_row[m]])].sum()) * face[po[m]]
    tl, ml = their_life[mv_row], life[mv_row]
    vig = (T[:, COL["kwa"]] & 32) > 0
    up = np.bincount(obj_row[mine[T[mine, COL["tapped"]] == 0]], minlength=n_row)[mv_row] - s(~vig[x])
    allfoe = np.flatnonzero(cr & (T[:, COL["mine"]] == 0))
    back = np.bincount(obj_row[allfoe], pw[allfoe], n_row)[mv_row]
    f = [s(~blockable[x]), s(~blockable[x] * pw[x]), s(blockable[x]), s(die[x]), s(free[x]), s(blockable[x] & ~wall[x]),
         s(die[x] * size[x]), s(free[x] * size[x]), sent, must, tl - must, tl - sent, sent >= tl, must >= tl, s(~face), up, back, ml - back]
    first = np.full(M, -1)
    first[k[::-1]] = np.arange(len(k))[::-1]
    R = np.zeros((M, 2 * len(RAW)))
    h = first >= 0
    rx = raw(T[x])
    R[h, :len(RAW)] = rx[first[h]]  # the first attacker's own bytes, and the sums over all attackers
    R[:, len(RAW):] = np.stack([np.bincount(k, rx[:, j], M) for j in range(rx.shape[1])], 1)
    R = np.concatenate([R, s(~face)[:, None]], 1)
    return np.stack([pn, s(pw[x])], 1), R, np.stack(f, 1).astype(np.float64)


N_FACTS = 2 + sum(map(len, BLOCK_FACTS.values())) + sum(map(len, ATTACK_FACTS.values()))


def fact_table(g):
    """The facts of every legal move of a net_study.Games, for its nets
    (config facts=1) -> (row of each move in the table, table on the device);
    row 0 = no facts (every decision but attacks and blocks)."""
    if "facts" not in g.extra:
        nb, na = (sum(map(len, F.values())) for F in (BLOCK_FACTS, ATTACK_FACTS))
        where, rows, at = np.zeros(len(g.legal.flat), np.int32), [np.zeros((1, N_FACTS), np.float32)], 1
        for c, goff in g.src:
            d = np.load(DIR / f"{'hold' if 'hold' in str(c) else 'sp'}-{c.name}.npz")
            first = g.legal.off[np.searchsorted(g.game, goff)]
            assert (g.game == goff + 999).any(), "whole chunks only"
            for kind, lo, n in (("block", 2, nb), ("attack", 2 + nb, na)):
                m = np.zeros((len(d[kind + "_mv"]), N_FACTS), np.float32)
                m[:, :2], m[:, lo:lo + n] = d[kind + "_total"], d[kind + "_facts"]
                i = first + d[kind + "_mv"]
                assert (g.afeat.flat[i, 5 if kind == "block" else 4] | (d[kind + "_npair"] == 0)).all()
                where[i] = at + np.arange(len(m))
                rows.append(m)
                at += len(m)
        T = np.concatenate(rows)
        T /= np.maximum(np.sqrt((T.astype(np.float64) ** 2).sum(0) / np.maximum((T != 0).sum(0), 1)), 1e-6)
        g.extra["facts"] = torch.from_numpy(where).to(g.dev), torch.from_numpy(T.astype(np.float32)).to(g.dev)
    return g.extra["facts"]


def chunks():
    return [("sp-" + c.name, c) for c in S.chunk_dirs(S.LAB / "sp-c08")] + [("hold-" + c.name, c) for c in S.chunk_dirs(S.LAB / "net-study/hold-c08")]


def cmd_facts(a):
    DIR.mkdir(parents=True, exist_ok=True)
    spec, cpu = S.load_spec(), torch.device("cpu")
    for name, c in chunks():
        out = DIR / f"{name}.npz"
        if out.exists():
            continue
        g = S.Games([c], spec, cpu, policy=True)
        t = load_tokens(g)
        T, tn, toff = t["f"].numpy().astype(np.int64), t["n"], t["off"].numpy()
        phase, turn = g.obs_np[:, 3:16].argmax(1), g.obs_np[:, 0].astype(int)
        res = {}
        for kn, kind in KIND.items():
            rows = np.flatnonzero(g.kind == kind)
            # the first later decision of the game after combat damage
            after = rows + 1
            while True:
                go = (after < g.n) & (g.game[np.minimum(after, g.n - 1)] == g.game[rows])
                i = np.minimum(after, g.n - 1)
                go &= (turn[i] == turn[rows]) & (phase[i] < DAMAGE)
                if not go.any():
                    break
                after = after + go
            over = (after >= g.n) | (g.game[np.minimum(after, g.n - 1)] != g.game[rows])
            nl = g.nlegal[rows]
            mv_row = np.repeat(np.arange(len(rows)), nl)
            mv = np.repeat(g.legal.off[rows] - (np.cumsum(nl) - nl), nl) + np.arange(nl.sum())
            pn_all = np.concatenate([np.fromfile(s / "tok.npair.u8", np.uint8) for s in sorted(c.glob("s[0-9]*"))]).astype(np.int64)
            pr_all = np.concatenate([np.fromfile(s / "tok.pair.i8", np.int8).reshape(-1, 2) for s in sorted(c.glob("s[0-9]*"))]).astype(np.int64)
            po_all = np.r_[0, np.cumsum(pn_all)]
            pn = pn_all[mv]
            po = np.r_[0, np.cumsum(pn)][:-1]
            pair = pr_all[np.repeat(po_all[mv] - po, pn) + np.arange(pn.sum())]
            n_obj = tn[rows]
            off = np.r_[0, np.cumsum(n_obj)]
            TT = T[np.repeat(toff[rows] - off[:-1], n_obj) + np.arange(n_obj.sum())]
            life = [g.life[rows, i].astype(int) for i in (0, 1)]
            fn = (lambda *z: block_facts(*z, life[0])) if kind == 2 else (lambda *z: attack_facts(*z, *life))
            total, R, Fx = fn(TT, off, rows, mv_row, pair, pn, po)
            af = g.afeat.flat[mv].copy()
            af[:, 70:] = 0  # the place in the list
            res |= {f"{kn}_{k}": v for k, v in dict(rows=rows, after=np.where(over, -1, after), nlegal=nl, obs=g.obs_np[rows], af=af, total=total.astype(np.float32),
                                                    raw=R.astype(np.float32), facts=Fx.astype(np.float32), act=g.act[rows], game=g.game[rows], y=g.y[rows],
                                                    flip=np.where(over, 1, np.where(g.mover[np.minimum(after, g.n - 1)] == g.mover[rows], 1, -1)),
                                                    npair=pn, mv=mv, logp=g.logp[rows]).items()}
        np.savez(out.with_suffix(".tmp.npz"), **res)
        os.replace(out.with_suffix(".tmp.npz"), out)
        print(name, {k: len(res[k + "_rows"]) for k in KIND}, flush=True)


# ── win chances and c08's move chances ──────────────────────────────────────

def cmd_values(a):
    st = S.on_device(a)
    nets = [S.load_saved(st, f"a-half{s}") for s in (0, 1)]
    c08 = S.load_net(S.C08, st.spec, st.dev)
    for name, c in chunks():
        out = DIR / f"v-{name}.npz"
        if out.exists():
            continue
        g = S.Games([c], st.spec, st.dev, policy=True)
        v = [2 * S.predict(m, cfg, g)["p"] - 1 for cfg, m in nets]
        lp, _ = S.policy_of(c08, g)
        n = int(name[-3:]) if name.startswith("sp-") else 99
        v = v[1] if n < 9 else v[0] if n < 18 else (v[0] + v[1]) / 2  # half s trained on games s x 9,000 on
        d = dict(np.load(DIR / f"{name}.npz"))
        res = {}
        for kn in KIND:
            r, af = d[kn + "_rows"], d[kn + "_after"]
            res |= {kn + "_v": v[r], kn + "_v2": np.where(af < 0, d[kn + "_y"], v[np.maximum(af, 0)] * d[kn + "_flip"]), kn + "_lp": lp[d[kn + "_mv"]]}
            assert np.abs(res[kn + "_lp"][np.r_[0, np.cumsum(d[kn + "_nlegal"])[:-1]] + d[kn + "_act"]] - d[kn + "_logp"]).max() < 1e-2
        np.savez(out, **res)
        print(name, S.ll_ev((v + 1) / 2, g.y), flush=True)
        del g
        torch.mps.empty_cache()


# ── the comparison ──────────────────────────────────────────────────────────

class Moves:
    """All attack or all block decisions of some games."""

    def __init__(self, kind: str, names: list[str], dev):
        D = [(dict(np.load(DIR / f"{n}.npz")), np.load(DIR / f"v-{n}.npz")) for n in names]
        cat = lambda k: np.concatenate([d[f"{kind}_{k}"] for d, _ in D])
        val = lambda k: np.concatenate([v[f"{kind}_{k}"] for _, v in D])
        self.game = np.concatenate([d[kind + "_game"] + 10 ** 5 * i for i, (d, _) in enumerate(D)])
        self.n_games = 1000 * len(names)
        nl = cat("nlegal").astype(np.int64)
        self.off, self.count = np.r_[0, np.cumsum(nl)[:-1]], nl
        self.y, self.v, self.v2, self.act = cat("y"), val("v"), val("v2"), cat("act").astype(np.int64)
        t = lambda x, dt=torch.float32: torch.from_numpy(np.ascontiguousarray(x)).to(dev, dt)
        self.obs = t(cat("obs"), torch.uint8)
        self.mine = t(self.off + self.act, torch.int64)
        self.row = t(np.repeat(np.arange(len(nl)), nl), torch.int64)
        self.d = t((self.v2 - self.v).astype(np.float32))
        self.lp = val("lp").astype(np.float64)
        self.part = {"af": t(cat("af")), "total": t(cat("total")), "raw": t(cat("raw")), "facts": t(cat("facts"))}


def inputs(kind: str, which: str) -> list[tuple[str, list[int] | None]]:
    """The input set's columns: (array, columns or all)."""
    facts, at, col = BLOCK_FACTS if kind == "block" else ATTACK_FACTS, 0, {}
    for g, names in facts.items():
        col[g] = list(range(at, at + len(names)))
        at += len(names)
    base = [("af", None)]
    if which == "today":
        return base
    base.append(("total", None))
    if which == "+sum":
        return base
    for w in which[1:].split("+"):
        if w in ("raw", "both"):
            base.append(("raw", None))
        if w in ("facts", "both"):
            base.append(("facts", None))
        if w in col:
            base.append(("facts", col[w]))
        if w.startswith("no-"):
            base.append(("facts", [c for g, cs in col.items() if g != w[3:] for c in cs]))
    return base


class Judge(nn.Module):
    """The play net's shape: trunk over the state, two layers over the move,
    a product of both, plus what the state alone says."""

    def __init__(self, d_obs, d_move, scale, width=256, blocks=2, head=128):
        super().__init__()
        self.stem = nn.Linear(d_obs, width)
        self.blocks = nn.ModuleList([nn.Sequential(nn.LayerNorm(width), nn.Linear(width, width), nn.ReLU(), nn.Linear(width, width)) for _ in range(blocks)])
        self.ln = nn.LayerNorm(width)
        self.base = nn.Linear(width, 1)
        self.q = nn.Linear(width, head)
        self.m1, self.m2 = nn.Linear(d_move, head), nn.Linear(head, head)
        self.bias = nn.Linear(head, 1)
        self.register_buffer("scale", scale)

    def forward(self, obs, move, row):
        h = F.relu(self.stem(obs))
        for b in self.blocks:
            h = h + b(h)
        z = F.relu(self.ln(h))
        u = F.relu(self.m2(F.relu(self.m1(move * self.scale))))
        return self.base(z)[row, 0] + (self.q(z)[row] * u).sum(1) / 11.3 + self.bias(u)[:, 0]


def run(kind, which, n_games, seed, tr: Moves, te: Moves, dev, obs_scale):
    sel = np.flatnonzero(tr.game // 10 ** 5 * 1000 + tr.game % 10 ** 5 < n_games)
    tune = sel[tr.game[sel] % 10 == 7]  # a tenth of the games stops the training
    fit = sel[tr.game[sel] % 10 != 7]
    which, *opts = which.split("@")
    parts = inputs(kind, which)
    move = lambda m: torch.cat([m.part[p] if c is None else m.part[p][:, c] for p, c in parts], 1)
    X, Xt = move(tr), move(te)
    scale = 1 / X[tr.mine[torch.from_numpy(fit).to(dev)]].pow(2).mean(0).sqrt().clamp(min=0.05)
    torch.manual_seed(seed)
    net = Judge(tr.obs.shape[1], X.shape[1], scale, **(dict(width=512, blocks=6, head=512) if "big" in opts else {})).to(dev)
    opt = torch.optim.AdamW(net.parameters(), lr=1e-3, weight_decay=0.05)
    rng = np.random.default_rng(seed)
    B = 1024
    ema = {k: v.detach().clone() for k, v in net.state_dict().items()}
    pred = lambda m, rows, x: torch.cat([net(m.obs[r].float() * obs_scale, x[m.mine[r]], torch.arange(len(r), device=dev)) for r in torch.from_numpy(rows).to(dev).split(16384)])
    best, best_sd, bad, step, ep = 1e9, None, 0, 0, 0
    per = max(1, len(fit) // B)
    total = max(600, 12 * per) * (6 if "long" in opts else 1)
    every = max(25, per // 2) * (3 if "long" in opts else 1)
    while step < total and bad < 8:
        p = rng.permutation(fit)
        for i in range(per):
            r = torch.from_numpy(p[i * B:(i + 1) * B]).to(dev)
            for g in opt.param_groups:
                g["lr"] = 1e-3 * min(1, (step + 1) / 50) * (0.5 + 0.5 * np.cos(np.pi * step / total))
            loss = F.mse_loss(net(tr.obs[r].float() * obs_scale, X[tr.mine[r]], torch.arange(len(r), device=dev)), tr.d[r])
            opt.zero_grad(set_to_none=True)
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            opt.step()
            step += 1
            with torch.no_grad():
                torch._foreach_lerp_(list(ema.values()), list(net.state_dict().values()), 1 - (1 - 1 / step) ** 9)
                if step % every == 0 or step == total:
                    live = {k: v.detach().clone() for k, v in net.state_dict().items()}
                    net.load_state_dict(ema)
                    e = F.mse_loss(pred(tr, tune, X), tr.d[torch.from_numpy(tune).to(dev)]).item()
                    if e < best:
                        best, bad, best_sd = e, 0, {k: v.clone() for k, v in ema.items()}
                    else:
                        bad += 1
                    net.load_state_dict(live)
            if step >= total or bad >= 8:
                break
        ep += 1
    net.load_state_dict(best_sd)
    with torch.no_grad():
        q = torch.cat([net(te.obs[r].float() * obs_scale, Xt[lo:hi], te.row[lo:hi] - r[0])
                       for r, lo, hi in ((torch.arange(i, min(i + 8192, len(te.obs)), device=dev), int(te.off[i]), int(te.off[min(i + 8192, len(te.obs)) - 1] + te.count[min(i + 8192, len(te.obs)) - 1]))
                                         for i in range(0, len(te.obs), 8192))]).cpu().numpy().astype(np.float64)
    return q, step


def score(m: Moves, q: np.ndarray) -> dict:
    """Per decision: squared error of the predicted change, and the two gains."""
    mine = m.off + m.act
    d = (m.v2 - m.v).astype(np.float64)
    lw = m.lp + ETA * (q - np.repeat(np.maximum.reduceat(q, m.off), m.count))
    p = np.exp(m.lp)
    z = np.add.reduceat(np.exp(lw), m.off) / np.add.reduceat(p, m.off)
    ratio = np.exp(lw[mine] - m.lp[mine]) / z
    new = np.exp(lw) / np.repeat(z, m.count)
    kl = np.add.reduceat(new * (np.log(np.maximum(new, 1e-300)) - m.lp), m.off)
    return {"se": (q[mine] - d) ** 2, "gain_v": (ratio - 1) * d, "gain_y": (ratio - 1) * (m.y - m.v), "kl": kl}


def cmd_fit(a):
    st = S.on_device(a)
    dev, out = st.dev, DIR / "fit.jsonl"
    done = {json.loads(x)["name"] for x in out.read_text().splitlines()} if out.exists() else set()
    obs_scale = torch.tensor(st.spec["obs_scale"], dtype=torch.float32, device=dev)
    end = time.time() + a.minutes * 60
    names = [n for n, _ in chunks()]
    (DIR / "q").mkdir(exist_ok=True)
    left = 0
    for kind in ("block", "attack"):
        groups = list(BLOCK_FACTS if kind == "block" else ATTACK_FACTS)
        main = ["today", "+sum", "+raw", "+facts", "+both"]
        todo = [(w, n, s) for n in (18000, 4000, 1000) for w in main for s in range(3)]
        todo += [(w, 18000, s) for w in ("+raw@long", "+facts@long", "+raw@big", "+raw@big@long") for s in range(2)]
        todo += [("+" + g, 18000, s) for g in groups for s in range(3)] + [("+no-" + g, 18000, s) for g in groups for s in range(3)]
        todo = [t for t in todo if f"{kind}{t[0]}-{t[1]}-s{t[2]}" not in done and re.search(a.only, f"{kind}{t[0]}-{t[1]}-s{t[2]}")]
        if not todo:
            continue
        if time.time() > end or S.STOP["now"]:
            left += len(todo)
            continue
        tr, te = Moves(kind, names[:18], dev), Moves(kind, names[18:], dev)
        var = np.var(te.v2 - te.v)
        for i, (w, n, s) in enumerate(todo):
            if time.time() > end or S.STOP["now"]:
                left += len(todo) - i
                break
            nm, t0 = f"{kind}{w}-{n}-s{s}", time.time()
            q, steps = run(kind, w, n, s, tr, te, dev, obs_scale)
            sc = score(te, q)
            np.savez(DIR / "q" / f"{nm}.npz", q=q.astype(np.float32), **{k: v.astype(np.float32) for k, v in sc.items()})
            row = {"name": nm, "kind": kind, "inputs": w, "games": n, "seed": s, "r2": 1 - float(sc["se"].mean() / var), "gain_v": float(sc["gain_v"].mean() * 50),
                   "gain_y": float(sc["gain_y"].mean() * 50), "kl": float(sc["kl"].mean()), "steps": steps, "secs": round(time.time() - t0, 1)}
            with open(out, "a") as f:
                f.write(json.dumps(row) + "\n")
            print(json.dumps(row), flush=True)
        del tr, te
        torch.mps.empty_cache()
    print(f"{left} left" if left else "all done", flush=True)


def cmd_report(a):
    names = [n for n, _ in chunks()][18:]
    rows = [json.loads(x) for x in (DIR / "fit.jsonl").read_text().splitlines()]
    for kind in KIND:
        if a.kind and kind != a.kind:
            continue
        m = Moves(kind, names, torch.device("cpu"))
        d = (m.v2 - m.v).astype(np.float64)
        _, gi = np.unique(m.game, return_inverse=True)
        G = gi.max() + 1
        W = np.random.default_rng(3).multinomial(G, np.full(G, 1 / G), size=2000).astype(np.float64)
        per = len(d) / m.n_games / 2  # decisions per player and game
        boot = lambda x: (W @ np.bincount(gi, x, G)) / (W @ np.bincount(gi, minlength=G))
        var, bvar = d.var(), boot(d * d) - boot(d) ** 2
        res = {}
        for w, n in dict.fromkeys((r["inputs"], r["games"]) for r in rows if r["kind"] == kind):
            q = [np.load(DIR / "q" / f"{r['name']}.npz") for r in rows if r["kind"] == kind and r["inputs"] == w and r["games"] == n]
            avg = {k: np.mean([x[k].astype(np.float64) for x in q], 0) for k in ("se", "gain_v", "gain_y", "kl")}
            res[w, n] = {"r2": (1 - avg["se"].mean() / var, 1 - boot(avg["se"]) / bvar), "gain_v": (avg["gain_v"].mean() * 50, boot(avg["gain_v"]) * 50),
                         "gain_y": (avg["gain_y"].mean() * 50, boot(avg["gain_y"]) * 50), "kl": avg["kl"].mean(), "seeds": len(q)}
        print(f"\n{kind}: {len(d)} decisions in {m.n_games} games ({per:.2f} per player and game); sd of the change {d.std() * 50:.1f} points")
        for (w, n), r in res.items():
            ref = res.get(("+raw", n if (("+raw", n) in res) else 18000))
            f = lambda k: f"{r[k][0]:+.4f}" if k == "r2" else f"{r[k][0]:+.2f} [{np.percentile(r[k][1], 2.5):+.2f}, {np.percentile(r[k][1], 97.5):+.2f}]"
            dl = lambda k, s=1: "[%+.4f, %+.4f]" % tuple(np.percentile((r[k][1] - ref[k][1]) * s, [2.5, 97.5]))
            print(f"{w:12s} {n:6d} games x{r['seeds']}  R2 {f('r2')} (vs +raw {r['r2'][0] - ref['r2'][0]:+.4f} {dl('r2')})  gain by value nets {f('gain_v')} (vs +raw {r['gain_v'][0] - ref['gain_v'][0]:+.3f} {dl('gain_v')})"
                  f"  by results {f('gain_y')}  x {per:.2f} = {r['gain_v'][0] * per:+.2f} per game  KL {r['kl']:.3f}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["facts", "values", "fit", "report"])
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    ap.add_argument("--minutes", type=float, default=13)
    ap.add_argument("--only", default="")
    ap.add_argument("--kind")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, S.on_signal)
    signal.signal(signal.SIGINT, S.on_signal)
    torch.set_num_threads(2)
    {"facts": cmd_facts, "values": cmd_values, "fit": cmd_fit, "report": cmd_report}[a.cmd](a)


if __name__ == "__main__":
    main()
