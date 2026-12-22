#!/usr/bin/env python3
# Copied verbatim from mtg/tools/net_study.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Offline study of the play net: do its size, its inputs or its targets limit
it? (report: mtg/research/bridge2/04-net-study.md)

usage: python3.12 mtg/tools/net_study.py run --batch BATCH.json [--minutes 14]
       python3.12 mtg/tools/net_study.py base            (score c08 and older nets)
       python3.12 mtg/tools/net_study.py roll [NAME...]  (saved nets on roll-c08)
       python3.12 mtg/tools/net_study.py export NAME OUT.safetensors
       python3.12 mtg/tools/net_study.py compare REF NAME... (paired by game)
       python3.12 mtg/tools/net_study.py where REF NAME...   (by turn and kind)
       python3.12 mtg/tools/net_study.py ceiling [NAME...]   (needs `roll`)
       python3.12 mtg/tools/net_study.py table [--like REGEX] [--by KEY,KEY]

`run` trains every configuration of BATCH (a JSON list of {"name", ...CFG
keys...}) that has no row in OUT/results.jsonl yet, one after the other, and
stops starting new ones after --minutes, so a long batch is several short
queue steps with the same command. SIGTERM / Ctrl-C (or the time limit in the
middle of a run) saves the run under OUT/ckpt and the next call continues it.

Data (all self-play of c08 = bridge-play i01960, split by GAME):
  train  lab/sp-c08/c000..c017 (the first `games` games, from game seed x games)
  tune   lab/net-study/hold-c08/c000 (1,000 games): early stopping, recipes
  test   lab/sp-c08/c018-19 + lab/net-study/hold-c08/c001-2 (4,000 games):
         what is reported
  roll   lab/net-study/roll-c08 (3,200 games), only for saved nets (`roll`)
roll-c08 has "rollout labels": at 3.5% of its decisions, 8 playouts to
the end in worlds resampled from what the mover knows (a k=1 search; the mean
outcome is read back out of the recorded improved policy, see `rollouts`).
Their mean is a far less noisy yardstick than the game's one result, and
their variance says how much of the result is knowable at all.

Tasks (CFG "task"):
  value   P(mover wins) from the public inputs; log-loss on the game's result
  distil  c08's policy over the legal moves; KL(c08 || net)
  joint   both
  adv     which legal move does better than c08's average choice, from the
          games' outcomes: the size of the next policy step (net_study_adv.py)
Early stopping: the EMA weights are scored on `tune` several times per epoch;
the best ones are scored on `test`, and every test prediction is saved in
OUT/preds/NAME.npz so runs are compared on the same games (paired bootstrap).
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import signal
import sys
import time
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import torch
import torch.nn.functional as F

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
import warnings  # noqa: E402

warnings.filterwarnings("ignore", message="Initializing zero-element")
from model import Net, export  # noqa: E402
from shards import Ragged, load_iteration  # noqa: E402

LAB = REPO / "mtg/data.nosync/lab"
SMOKE = bool(os.environ.get("NET_STUDY_SMOKE"))  # a quick test: held-out games from sp-c08, results elsewhere
OUT = LAB / ("net-study/smoke" if SMOKE else "net-study")
RUN = REPO / "mtg/data.nosync/runs/bridge-play"
C08 = RUN / "nets/i01960.safetensors"
ROLL_SIMS, ROLL_CS, ROLL_CV = 8, 1.0, 50.0  # roll-c08's search settings

CFG = dict(task="value", arch="mlp", inputs="full", width=256, blocks=6, head=128, games=18000, seed=0,
           lr=3e-4, wd=0.01, iddrop=0.0, libdrop=0.0, hdrop=0.0, batch=4096, epochs=6.0, evals=4, patience=8, gamma=8.0, loss="bce",
           init="", freeze=0, trunk_lr=1.0, aux={}, vcoef=0.25, save=0, clip=1.0, sched="const", lam=0.0, boot=[], tok={}, aug=0.0, facts=0)

STOP = {"now": False}


def on_signal(*_):
    STOP["now"] = True


# ── data ────────────────────────────────────────────────────────────────────

class Disk:
    """Rows of one byte array that lies in many files. Memory-mapped: a batch
    is read when it is needed, and the pages count as file cache, not as this
    process's memory."""

    def __init__(self, width: int):
        self.width, self.parts, self.start = width, [], [0]

    def add(self, path: Path, keep: np.ndarray | None):
        """keep = the wanted rows of the file (None: all)."""
        n = os.path.getsize(path) // self.width if keep is None else len(keep)
        if n:
            self.parts.append((np.memmap(path, np.uint8, "r").reshape(-1, self.width), keep))
            self.start.append(self.start[-1] + n)

    def __len__(self):
        return self.start[-1]

    def take(self, rows) -> np.ndarray:
        rows = np.asarray(rows, np.int64)
        out = np.empty((len(rows), self.width), np.uint8)
        part = np.searchsorted(self.start, rows, "right") - 1
        order = np.argsort(part, kind="stable")
        cut = np.flatnonzero(np.diff(part[order], prepend=-1, append=-1)) if len(rows) else [0]
        for a, b in zip(cut[:-1], cut[1:]):
            i = order[a:b]
            k = part[i[0]]
            m, keep = self.parts[k]
            loc = rows[i] - self.start[k]
            out[i] = m[loc if keep is None else keep[loc]]
        return out

    def __getitem__(self, key):
        """[rows] or [rows, columns], as for one big array."""
        rows, cols = key if isinstance(key, tuple) else (key, slice(None))
        if isinstance(rows, slice):
            rows = np.arange(*rows.indices(len(self)))
        if np.ndim(rows) == 0:
            return self.take([rows])[0][cols]
        return np.concatenate([self.take(rows[i:i + 65536])[:, cols] for i in range(0, max(len(rows), 1), 65536)])


class Games:
    """Decisions of some game chunks, compact, with the value labels. The two
    big arrays (dense bytes `obs_np`, move features `afeat.flat`) stay on
    disk; `o(rows)` and `actions` send a batch's rows to the device."""

    def __init__(self, chunks: list[Path], spec: dict, dev, first: int = 0, n_games: int | None = None, policy: bool = True):
        self.spec, self.dev = spec, dev
        keep = {k: [] for k in ("ids", "legal", "nlegal", "act", "logp", "kind", "mover", "y", "game", "turn", "life")}
        self.obs_np, self.afeat = Disk(spec["d_obs"]), SimpleNamespace(flat=Disk(spec["d_action"]))
        pad = spec["n_sparse"]
        goff, want = 0, None if n_games is None else (first, first + n_games)
        self.src = []  # (chunk path, its first game index here)
        for c in chunks:
            b = load_iteration(c, spec)
            sel = np.ones(len(b["act"]), bool)
            if want is not None:
                lo, hi = want[0] - goff, want[1] - goff
                if hi <= 0 or lo >= b["n_games"]:
                    goff += b["n_games"]
                    continue
                sel = (b["game"] >= lo) & (b["game"] < hi)
            rows = np.flatnonzero(sel)
            v, r, col, w = Ragged(b["sp"].astype(np.int16), b["nsp"]).take(rows)
            keep["ids"].append((v, r, col, w, len(rows)))
            keep["turn"].append(b["obs"][rows, 0])
            keep["life"].append(b["obs"][rows][:, [48, 72]].astype(np.int16) - 20)
            o = 0
            for s in sorted(c.glob("s[0-9]*")):
                n = os.path.getsize(s / "act.u16") // 2
                k = sel[o:o + n]
                self.obs_np.add(s / "obs.u8", None if k.all() else np.flatnonzero(k))
                if policy:
                    self.afeat.flat.add(s / "afeat.u8", None if k.all() else np.flatnonzero(np.repeat(k, b["nlegal"][o:o + n])))
                o += n
            assert o == len(sel)
            keep["y"].append(((b["score_rel"][:, 0] - b["score_rel"][:, 1]) / 2)[rows].astype(np.float32))
            keep["game"].append((b["game"][rows] + goff).astype(np.int32))
            for k in ("nlegal", "act", "logp", "kind", "mover"):
                keep[k].append(b[k][rows].astype(np.float32 if k == "logp" else np.int32))
            if policy:
                keep["legal"].append(Ragged(b["legal"].astype(np.int32), b["nlegal"]).take(rows)[0])
            if "hastgt" in b:
                t = np.concatenate([b["target"]])
                self._tg = getattr(self, "_tg", []) + [(sum(map(len, keep["y"][:-1])), Ragged(t, b["nlegal"]), rows, b["hastgt"][rows])]
            self.src.append((c, goff))
            goff += b["n_games"]
            del b
        W = max(max(a[3] for a in keep["ids"]), 1)
        self.n, o = sum(a[4] for a in keep["ids"]), 0
        self.ids = torch.empty((self.n, W), dtype=torch.int16, device=dev)
        for i, (v, r, col, _, n) in enumerate(keep["ids"]):
            a = np.full((n, W), pad, np.int16)
            a[r, col] = v
            self.ids[o:o + n] = torch.from_numpy(a).to(dev)
            keep["ids"][i] = None
            o += n
        assert len(self.obs_np) == self.n
        for k in ("nlegal", "act", "logp", "kind", "mover", "y", "game", "turn", "life"):
            setattr(self, k, np.concatenate(keep[k]))
        self.games = np.unique(self.game)
        self.y_t = torch.from_numpy(self.y).to(dev)
        if policy:
            self.legal = Ragged(np.concatenate(keep["legal"]), self.nlegal.astype(np.int64))
            assert len(self.afeat.flat) == len(self.legal.flat)
        self.extra = {}

    def o(self, rows: np.ndarray):
        """The dense bytes of a batch, on the device."""
        return torch.from_numpy(self.obs_np.take(rows)).to(self.dev)

    def moves(self, rows: np.ndarray, r):
        """The legal moves of a batch, as places in the flat lists of all legal
        moves -> (place, row, col, longest). rows on the host = r on the device."""
        if not hasattr(self, "off_t"):
            t = lambda x: torch.from_numpy(x).to(self.dev)
            self.off_t, self.cnt_t = t(self.legal.off[:-1]), t(self.nlegal.astype(np.int64))
            self.legal_t = t(self.legal.flat)
        c, n = self.cnt_t[r], self.nlegal[rows]
        many = lambda x: torch.repeat_interleave(x, c, output_size=int(n.sum()))
        row = many(torch.arange(len(rows), device=self.dev))
        col = torch.arange(int(n.sum()), device=self.dev) - many(torch.cumsum(c, 0) - c)
        return many(self.off_t[r]) + col, row, col, int(n.max())

    def actions(self, rows: np.ndarray, r):
        """-> ids [B, L], mask, (features, row, col): Net.policy_logits'
        arguments; and the moves' places in the flat lists."""
        at, row, col, L = self.moves(rows, r)
        ids = torch.zeros(len(rows), L, dtype=torch.int64, device=self.dev).index_put((row, col), self.legal_t[at].long())
        mask = torch.zeros(len(rows), L, dtype=torch.bool, device=self.dev).index_put((row, col), torch.ones_like(row, dtype=torch.bool))
        n = self.nlegal[rows]
        at_np = np.repeat(self.legal.off[rows] - (np.cumsum(n) - n), n) + np.arange(n.sum())  # = at, on the host
        return ids, mask, (torch.from_numpy(self.afeat.flat.take(at_np)).to(self.dev), row, col), at


def cached(g: Games, key: str, flat: bool, compute) -> np.ndarray:
    """What a fixed net says about these games, one file per chunk of games in
    OUT/cache. flat: one number per legal move, else per decision. `compute`
    gives it for all of g at once."""
    ends = [np.searchsorted(g.game, o) for _, o in g.src] + [g.n]
    whole = all(len(np.unique(g.game[a:b])) == 1000 for a, b in zip(ends[:-1], ends[1:]))
    d = OUT / "cache"
    files = [d / f"{key}-{c.parent.name}-{c.name}.npy" for c, _ in g.src]
    if whole and all(f.exists() for f in files):
        x = np.concatenate([np.load(f) for f in files])
        assert len(x) == (len(g.legal.flat) if flat else g.n)
        return x
    x = compute()
    if whole:
        d.mkdir(parents=True, exist_ok=True)
        for f, a, b in zip(files, ends[:-1], ends[1:]):
            part = x[g.legal.off[a]:g.legal.off[b]] if flat else x[a:b]
            np.save(f.with_suffix(".tmp.npy"), part)
            os.replace(f.with_suffix(".tmp.npy"), f)
    return x


def chunk_dirs(d: Path, lo: int = 0, hi: int = 10 ** 6) -> list[Path]:
    return [c for c in sorted(d.glob("c[0-9]*")) if lo <= int(c.name[1:]) < hi and (c / "done").exists()]


# ── the net on padded ids ───────────────────────────────────────────────────

def id_table(net: Net, inputs: str):
    """Per sparse id, the vector added to the stem: the free vector, the one
    computed from the card's rules, or both (as Net.trunk adds them)."""
    T, ctx = None, 0.0
    if inputs in ("full", "noent"):
        T = net.sparse.weight
    net._enc_cache = None
    if inputs in ("full", "ents"):
        enc = net._enc()
        net._enc_cache = enc
        per = net.ent_out(enc).reshape(-1, net.width)[: net.n_sparse]
        T = per if T is None else T + per
        ctx = net.ent_ctx(enc[net.ent["context_row"]])[None, :]
    return T, ctx


def bag(ids, n: int, drop: float = 0.0, libdrop: float = 0.0, train: bool = False):
    """[B, L] padded ids -> [B, n] counts (the padding column is cut off).
    In training each id is dropped with probability `drop` (`libdrop` for my
    library's cards, slot 11: they spell out my decklist)."""
    ids = ids.long()
    w = torch.ones(ids.shape, device=ids.device)
    if train and (drop or libdrop):
        p = torch.where(ids % 14 == 11, max(drop, libdrop), drop)
        w = (torch.rand(ids.shape, device=ids.device) >= p).float() / (1 - p)
    return torch.zeros(ids.shape[0], n + 1, device=ids.device).scatter_add_(1, ids, w)[:, :n]


def trunk(net: Net, obs, ids, inputs: str, iddrop: float = 0.0, train: bool = False, libdrop: float = 0.0, hdrop: float = 0.0):
    h = net.stem(obs.float() * net.obs_scale)
    net._enc_cache = None
    if inputs != "dense":
        T, ctx = id_table(net, inputs)
        h = h + bag(ids, net.n_sparse, iddrop, libdrop, train) @ T + ctx
    h = F.relu(h)
    for b in net.blocks:
        h = b(h) if not (hdrop and train) else h + b.fc2(F.dropout(F.relu(b.fc1(b.ln(h))), hdrop))
    return F.relu(net.ln_f(h))


def win_logit(net: Net, z, loss: str):
    v = net.value2(F.relu(net.value1(z)))
    if loss == "mse":
        return v
    return v[:, 0] - v[:, 1]


def to_p(out, loss: str):
    """Network output -> P(mover wins)."""
    if loss == "mse":
        return (0.5 + 0.25 * (out[:, 0] - out[:, 1])).clamp(0.005, 0.995)
    return torch.sigmoid(out)


# ── references ──────────────────────────────────────────────────────────────

def load_spec() -> dict:
    return json.loads((LAB / "sp-c08/spec.json").read_text())


def entities(spec: dict) -> np.ndarray:
    return np.fromfile(RUN / "entities.f32", dtype=np.float32).reshape(spec["entity"]["n_rows"], -1)


def load_net(path: Path, spec: dict, dev) -> Net:
    from safetensors import safe_open
    with safe_open(str(path), "pt") as f:
        sd = {k: f.get_tensor(k) for k in f.keys()}
        m = f.metadata()
    net = Net(spec, width=int(m["width"]), blocks=int(m["blocks"]), head=sd["value1.weight"].shape[0],
              ids="sparse.weight" in sd, ent_hidden=sd["ent1.weight"].shape[0])
    miss = net.load_state_dict(sd, strict=False)
    assert not miss.unexpected_keys, miss
    net.set_entities(entities(spec))
    return net.to(dev).eval()


@torch.no_grad()
def policy_of(net, g: Games, inputs: str = "full", bs: int = 8192, fwd=None):
    """-> flat log-probs over the legal moves (aligned with g.legal), and the
    P(win) of its value head (mse-trained)."""
    lp, p = np.zeros(len(g.legal.flat), np.float32), np.zeros(g.n, np.float32)
    for i in range(0, g.n, bs):
        rows = np.arange(i, min(g.n, i + bs))
        r = torch.from_numpy(rows).to(g.dev)
        z = trunk(net, g.o(rows), g.ids[r], inputs) if fwd is None else fwd(net, g, rows, r)
        ids, mask, act, _ = g.actions(rows, r)
        l = F.log_softmax(net.policy_logits(z, ids, mask, act), 1)
        lp[g.legal.off[i]:g.legal.off[rows[-1] + 1]] = l[act[1], act[2]].cpu().numpy()
        p[rows] = to_p(net.value2(F.relu(net.value1(z))), "mse").cpu().numpy()
    return lp, p


def rollouts(g: Games, lp: np.ndarray, root_p: np.ndarray):
    """Mean outcome (-1..1) of the playouts at roll-c08's searched rows.

    The search had one candidate, so its improved policy is softmax(log-prob +
    s x (q - v_mix) on that candidate), with s = (c_visit + sims) x c_scale and
    v_mix = (root value + sims x q) / (1 + sims): everything but q is known.
    Which move was simulated is the one whose ratio is off; with two legal
    moves either could be, and the one whose q is a multiple of 2 / sims is
    taken. -> (rows, mean outcome, lattice error)."""
    n = ROLL_SIMS
    s = (ROLL_CV + n) * ROLL_CS / (1 + n)
    rows, qs, errs = [], [], []
    for base, tg, src, has in getattr(g, "_tg", []):
        for k in np.flatnonzero(has):
            i = base + k
            a, b = g.legal.off[i], g.legal.off[i + 1]
            t = tg.flat[tg.off[src[k]]:tg.off[src[k] + 1]].astype(np.float64)
            d = np.log(np.maximum(t, 1e-300)) - lp[a:b]
            rv, best = (root_p[i] * 2 - 1) * 2, None
            for c in range(len(d)):
                o = np.delete(d, c)
                m = np.median(o)
                q = rv + (d[c] - m) / s
                lat = q * n / 2
                e = abs(lat - round(lat)) + (0 if len(o) < 2 else np.abs(o - m).max()) + (9 if abs(q) > 2.01 else 0)
                if best is None or e < best[0]:
                    best = (e, round(lat) / n)
            rows.append(i); qs.append(best[1]); errs.append(best[0])
    return np.array(rows, np.int64), np.array(qs, np.float32), np.array(errs, np.float32)


# ── metrics ─────────────────────────────────────────────────────────────────

def ll_ev(p: np.ndarray, y: np.ndarray):
    p = np.clip(p.astype(np.float64), 1e-4, 1 - 1e-4)
    t = (y + 1) / 2
    ll = -(t * np.log(p) + (1 - t) * np.log(1 - p)).mean()
    return float(ll), float(1 - np.var(y - (2 * p - 1)) / np.var(y))


@torch.no_grad()
def predict(model, cfg: dict, g: Games, bs: int = 16384, teacher=None):
    """-> {"p": P(win) per row} and/or {"kl", "agree"} per row."""
    out = {}
    model.eval()
    if cfg["task"] != "distil":
        out["p"] = np.zeros(g.n, np.float32)
    if cfg["task"] != "value":
        out["kl"], out["agree"], bs = np.zeros(g.n, np.float32), np.zeros(g.n, bool), 8192
    order = np.arange(g.n)
    if hasattr(model, "order"):  # rows with similar object counts together
        from net_study_tokens import load_tokens
        order, bs = np.argsort(load_tokens(g)["n"], kind="stable"), 4096
    for i in range(0, g.n, bs):
        rows = order[i:i + bs]
        r = torch.from_numpy(rows).to(g.dev)
        z = model.z(g, rows, r, False)
        if "p" in out:
            out["p"][rows] = to_p(win_logit(model.net, z, cfg["loss"]), cfg["loss"]).cpu().numpy()
        if "kl" in out:
            kl, ag = kl_of(*model.logits(g, rows, r, z), teacher)
            out["kl"][rows], out["agree"][rows] = kl.cpu().numpy(), ag.cpu().numpy()
    model.train()
    return out


# ── models ──────────────────────────────────────────────────────────────────

class Mlp(torch.nn.Module):
    """model.py's Net, on padded ids."""

    def __init__(self, cfg: dict, spec: dict, dev):
        super().__init__()
        self.cfg, spec0 = cfg, spec
        if cfg["facts"]:  # moves of combat decisions also say what the fight would do
            from net_study_combat import N_FACTS
            spec = {**spec, "d_action": spec["d_action"] + N_FACTS, "action_scale": list(spec["action_scale"]) + [1.0] * N_FACTS}
        self.net = Net(spec, width=cfg["width"], blocks=cfg["blocks"], head=cfg["head"], ids=cfg["inputs"] in ("full", "noent"))
        self.net.set_entities(entities(spec))
        if cfg["init"]:
            src = load_net(C08 if cfg["init"] == "c08" else Path(cfg["init"]), spec0, "cpu").state_dict()
            if cfg["facts"]:  # new move features join with fresh weights
                src["act1.weight"] = torch.cat([src["act1.weight"], self.net.act1.weight.detach()[:, src["act1.weight"].shape[1]:]], 1)
            self.net.load_state_dict(src, strict=False)
            for m in ("value1", "value2"):  # a fresh head on the old trunk
                getattr(self.net, m).reset_parameters()
            if cfg["task"] == "adv":  # its policy head starts from "no move is better"
                for m in (self.net.policy, self.net.act_q):
                    torch.nn.init.zeros_(m.weight)
                    torch.nn.init.zeros_(m.bias)
        self.net.to(dev)

    def z(self, g: Games, rows, r, train: bool):
        c = self.cfg
        return trunk(self.net, g.o(rows), g.ids[r], c["inputs"], c["iddrop"], train, c["libdrop"], c["hdrop"])

    def logits(self, g: Games, rows, r, z):
        ids, mask, act, at = g.actions(rows, r)
        if self.cfg["facts"]:
            from net_study_combat import fact_table
            where, table = fact_table(g)
            act = (torch.cat([act[0].float(), table[where[at]]], 1), act[1], act[2])
        return self.net.policy_logits(z, ids, mask, act), mask, act, at


def kl_of(lg, mask, act, at, teacher):
    """KL(teacher || net) and whether both would play the same move, per row."""
    lp = F.log_softmax(lg, 1)
    t = torch.full(lp.shape, -1e9, device=lp.device).index_put((act[1], act[2]), teacher.on_dev[at])
    return (t.exp() * (t - lp).masked_fill(~mask, 0)).sum(1), lp.argmax(1) == t.argmax(1)


class Mixed:
    """A batch in which a share of the states is half one real state, half
    another: the teacher can say what it would do there too, so a student
    learns its function and not only its answers on the games at hand
    (Beyer et al. 2022, "A good teacher is patient and consistent")."""
    BLOCKS = [(0, 48), (48, 72), (72, 96)] + [(96 + 14 * k, 110 + 14 * k) for k in range(24)] + [(432, 448)]

    def __init__(self, g: Games, rows, r, share: float, pad: int):
        obs, ids, B, dev = g.o(rows), g.ids[r], len(r), r.device
        self.other = torch.randperm(B, device=dev)
        keep = torch.where(torch.rand(B, 1, device=dev) < share, torch.rand(B, 1, device=dev), 1.0)  # how much of the own state stays
        w = torch.zeros(B, obs.shape[1], dtype=torch.bool, device=dev)
        own = torch.rand(B, len(self.BLOCKS), device=dev) < keep
        for k, (a, b) in enumerate(self.BLOCKS):
            w[:, a:b] = own[:, [k]]
        self.obs = torch.where(w, obs, obs[self.other])
        self.o = lambda _: self.obs
        empty = torch.full_like(ids, pad)
        self.ids = torch.cat([torch.where(torch.rand(ids.shape, device=dev) < keep, ids, empty),
                              torch.where(torch.rand(ids.shape, device=dev) < keep, empty, ids[self.other])], 1)
        self.extra = {}


def make(cfg: dict, spec: dict, dev):
    torch.manual_seed(cfg["seed"])
    if cfg["arch"] == "mlp":
        return Mlp(cfg, spec, dev)
    from net_study_tokens import TokenModel
    return TokenModel(cfg, spec, dev)


# ── training ────────────────────────────────────────────────────────────────

class Study:
    def __init__(self, dev):
        self.spec, self.dev = load_spec(), dev
        self.cache = {}
        self.teacher_net = None

    def games(self, which: str, n: int = 0, seed: int = 0, policy: bool = False) -> Games:
        if which == "train" and (seed + 1) * n > 18000:
            seed = 0  # not enough games for other ones: the same games again
        key = (which, n, seed) if which == "train" else which
        have = self.cache.get(key)
        if have is not None and (not policy or hasattr(have, "afeat")):
            return have
        if which == "train":  # one training set in memory at a time
            self.cache = {k: v for k, v in self.cache.items() if not isinstance(k, tuple)}
            torch.mps.empty_cache()
            cs = chunk_dirs(LAB / "sp-c08", 0, 18)
            total = 1000 * len(cs)
            first = seed * n
            if first + n > total:
                raise SystemExit(f"only {total} training games finished, {n} wanted")
            g = Games(cs, self.spec, self.dev, first, n, policy)
        elif SMOKE:
            g = Games(chunk_dirs(LAB / "sp-c08", 6 + (which == "test"), 7 + (which == "test")), self.spec, self.dev, policy=policy)
        else:
            cs = {"tune": chunk_dirs(OUT / "hold-c08", 0, 1), "test": chunk_dirs(LAB / "sp-c08", 18, 20) + chunk_dirs(OUT / "hold-c08", 1, 3),
                  "roll": chunk_dirs(OUT / "roll-c08")}[which]
            if len(cs) != {"tune": 1, "test": 4, "roll": 8}[which]:
                raise SystemExit(f"the {which} games are not finished")
            g = Games(cs, self.spec, self.dev, policy=policy)
        self.cache[key] = g
        return g

    def teacher(self, g: Games) -> Ragged:
        if "teacher" not in g.extra:
            if self.teacher_net is None:
                self.teacher_net = load_net(C08, self.spec, self.dev)
            both = {}

            def ask(i):
                if not both:
                    both[0], both[1] = policy_of(self.teacher_net, g)
                return both[i]
            lp, p = cached(g, "c08-lp", True, lambda: ask(0)), cached(g, "c08-p", False, lambda: ask(1))
            act = lp[g.legal.off[:-1] + g.act]
            par = float(np.abs(act - g.logp).max())
            print(f"  teacher: parity with the recorded log-probs {par:.1e}", flush=True)
            assert par < 2e-3, "the teacher's log-probs differ from the recorded ones"
            g.extra["teacher"], g.extra["c08_p"] = Ragged(lp, g.nlegal.astype(np.int64)), p
            g.extra["teacher"].on_dev = torch.from_numpy(lp).to(g.dev)
        return g.extra["teacher"]


def boot_values(st: Study, cfg: dict, tr: Games) -> np.ndarray:
    """P(win) of every training decision from the two nets cfg["boot"], each
    trained on the other half of these games (games = half, seeds 0 and 1)."""
    out, first = np.zeros(tr.n, np.float32), tr.game < tr.game.min() + cfg["games"] // 2
    for name, mine in zip(cfg["boot"], (~first, first)):
        c, m = load_saved(st, name)
        assert c["games"] * 2 == cfg["games"], "the nets must split these games in halves"
        out[mine] = cached(tr, name, False, lambda: predict(m, c, tr)["p"])[mine]
    return out


def train(st: Study, cfg: dict, deadline: float) -> dict | None:
    """Train one configuration; None if it had to stop early (it is saved)."""
    t0 = time.time()
    pol = cfg["task"] != "value"
    tr = st.games("train", cfg["games"], cfg["seed"], pol)
    tu = st.games("tune", policy=pol)
    T_tr, T_tu = (st.teacher(tr), st.teacher(tu)) if pol else (None, None)
    y_t, adv = tr.y_t, None
    if cfg["task"] == "adv":
        from net_study_adv import Adv, summary
        adv = Adv(st, cfg)
        adv.prepare(tr, "train")
        adv.prepare(tu, "tune")
    elif cfg["lam"]:  # the value target is a TD(lambda) return over other nets' values
        from net_study_aux import td_targets
        y_t = torch.from_numpy(td_targets(tr, 2 * boot_values(st, cfg, tr) - 1, cfg["lam"])).to(st.dev)
    assert not cfg["aug"] or (cfg["task"] == "distil" and cfg["arch"] == "mlp")
    model = make(cfg, st.spec, st.dev)
    aux = None
    if cfg["aux"]:
        from net_study_aux import Aux
        aux = Aux(cfg, tr, tu, model, st)
    params = [p for p in model.parameters() if p.requires_grad]
    named = [(n, p) for n, p in model.named_parameters()]
    if aux:
        named += [("aux." + n, p) for n, p in aux.named_parameters()]
    heads = ("net.value1", "net.value2", "aux.") + (("net.policy", "net.act_q", "net.act1", "net.act2", "net.ent_act") if adv else ())
    head = lambda n: n.startswith(heads)
    if cfg["freeze"]:
        named = [(n, p) for n, p in named if head(n)]
    groups = {}
    for n, p in named:
        k = (p.ndim >= 2, cfg["trunk_lr"] if not head(n) else 1.0)
        groups.setdefault(k, []).append(p)
    opt = torch.optim.AdamW([{"params": ps, "weight_decay": cfg["wd"] if d else 0.0, "lr": cfg["lr"] * m, "m": m}
                             for (d, m), ps in groups.items()], lr=cfg["lr"])
    params = [p for _, p in named]
    n_par = 0
    ema = {k: v.detach().clone() for k, v in model.state_dict().items()}
    B, steps_ep = cfg["batch"], max(1, tr.n // cfg["batch"])
    every = max(8, round(steps_ep / cfg["evals"]))
    total = int(cfg["epochs"] * steps_ep)
    state = {"step": 0, "best": None, "best_step": 0, "curve": [], "secs": 0.0}
    ck = OUT / "ckpt" / f"{cfg['name']}.pt"
    best_sd = None
    if ck.exists():
        s = torch.load(ck, map_location=st.dev, weights_only=False)
        model.load_state_dict(s["model"]); opt.load_state_dict(s["opt"]); state, best_sd = s["state"], s["best_sd"]
        ema = s["ema"]
        if aux:
            aux.load_state_dict(s["aux"])
        print(f"  resumed at step {state['step']}", flush=True)
    key = {"value": "ll", "joint": "ll", "distil": "kl", "adv": "mq"}[cfg["task"]]
    perm, perm_ep = None, -1
    run_loss, run_n = 0.0, 0

    def evaluate():
        nonlocal best_sd, run_loss, run_n
        live = {k: v.detach().clone() for k, v in model.state_dict().items()}
        model.load_state_dict(ema)
        o = predict(model, cfg, tu, teacher=T_tu) if not adv else {}
        row = {"step": state["step"], "epoch": round(state["step"] / steps_ep, 3), "train": round(float(run_loss) / max(run_n, 1), 5)}
        if "p" in o:
            row["ll"], row["ev"] = ll_ev(o["p"], tu.y)
        if "kl" in o:
            row["kl"], row["agree"] = float(o["kl"].mean()), float(o["agree"].mean())
        state["curve"].append(row)
        if adv:
            e = adv.evaluate(model, tu, T_tu, False)
            row["mse"], row["mse0"] = float(e["se"].mean() / adv.sd ** 2), float(e["se0"].mean() / adv.sd ** 2)
            row["mq"] = float((e["se"].astype(np.float64) - e["se0"]).mean() / adv.sd ** 2) * 100  # what knowing the move explains, in % of the variance
        m = row[key]
        if not math.isfinite(m):
            raise RuntimeError("non-finite tune loss")
        if state["best"] is None or m < state["best"]:
            state["best"], state["best_step"] = m, state["step"]
            best_sd = {k: v.clone() for k, v in ema.items()}
        model.load_state_dict(live)
        run_loss, run_n = 0.0, 0
        return row

    model.train()
    while state["step"] < total:
        ep, i = divmod(state["step"], steps_ep)
        if ep != perm_ep:
            rng = np.random.default_rng([cfg["seed"], ep])
            perm, perm_ep = rng.permutation(tr.n), ep
            if hasattr(model, "order"):
                perm = model.order(tr, perm, B, rng)
        rows = perm[i * B:(i + 1) * B]
        r = torch.from_numpy(rows).to(st.dev)
        warm = min(1.0, (state["step"] + 1) / 50)
        for gr in opt.param_groups:
            gr["lr"] = cfg["lr"] * gr["m"] * warm * (0.5 + 0.5 * math.cos(math.pi * state["step"] / total) if cfg["sched"] == "cos" else 1.0)
        if cfg["aug"]:
            mixed, at = Mixed(tr, rows, r, cfg["aug"], st.spec["n_sparse"]), torch.arange(len(r), device=st.dev)
            z = model.z(mixed, rows, at, True)
        elif cfg["freeze"]:
            with torch.no_grad():
                z = model.z(tr, rows, r, True)
        else:
            z = model.z(tr, rows, r, True)
        loss = 0.0
        if adv:
            loss = adv.loss(model, tr, rows, r, z, T_tr)
        elif cfg["task"] != "distil":
            o, y = win_logit(model.net, z, cfg["loss"]), y_t[r]
            if cfg["loss"] == "mse":
                vl = ((o - torch.stack([y, -y], 1)) ** 2).mean()
            else:
                vl = F.binary_cross_entropy_with_logits(o, (y + 1) / 2)
            loss = loss + vl * (cfg["vcoef"] if cfg["task"] == "joint" else 1.0)
        if cfg["aug"]:
            ids, mask, act, _ = tr.actions(rows, r)
            with torch.no_grad():
                tl = F.log_softmax(st.teacher_net.policy_logits(trunk(st.teacher_net, mixed.obs, mixed.ids, "full"), ids, mask, act), 1)
            sl = F.log_softmax(model.net.policy_logits(z, ids, mask, act), 1)
            loss = loss + (tl.exp() * (tl - sl).masked_fill(~mask, 0)).sum(1).mean()
        elif pol and not adv:
            loss = loss + kl_of(*model.logits(tr, rows, r, z), T_tr)[0].mean()
        main = loss.detach()
        if aux:
            loss = loss + aux.loss(z, rows, r)
        opt.zero_grad(set_to_none=True)
        loss.backward()
        if not n_par:  # weights the loss reaches (a dense net has unused card tables)
            n_par = sum(p.numel() for p in model.parameters() if p.grad is not None or cfg["freeze"])
        torch.nn.utils.clip_grad_norm_(params, cfg["clip"])
        opt.step()
        state["step"] += 1
        t = state["step"]
        # Power-function EMA (Karras et al. 2023): its window grows with t.
        beta = (1 - 1 / t) ** (cfg["gamma"] + 1)
        with torch.no_grad():
            torch._foreach_lerp_(list(ema.values()), [v for v in model.state_dict().values()], 1 - beta)
        run_loss, run_n = run_loss + main, run_n + 1
        if t % every == 0 or t == total:
            row = evaluate()
            if t - state["best_step"] >= cfg["patience"] * every:
                break
            if STOP["now"] or time.time() > deadline:
                state["secs"] += time.time() - t0
                ck.parent.mkdir(exist_ok=True)
                torch.save({"model": model.state_dict(), "opt": opt.state_dict(), "ema": ema, "best_sd": best_sd, "state": state,
                            "aux": aux.state_dict() if aux else None}, ck.with_suffix(".tmp"))
                os.replace(ck.with_suffix(".tmp"), ck)
                print(f"  stopped at step {t}, epoch {row['epoch']}; saved", flush=True)
                return None
    # The best weights, on the games nothing was tuned on.
    te = st.games("test", policy=pol)
    T_te = st.teacher(te) if pol else None
    model.load_state_dict(best_sd)
    if adv:
        adv.prepare(te, "test")
        test, o = summary(adv.evaluate(model, te, T_te, True), adv.prepare(te)[2])
    else:
        test, o = {}, predict(model, cfg, te, teacher=T_te)
    secs = state["secs"] + time.time() - t0
    best = min(state["curve"], key=lambda r: r[key])
    row = {"cfg": cfg, "params": n_par, "train_rows": tr.n, "secs": round(secs), "steps": state["step"], "best_step": state["best_step"],
           "best_epoch": best["epoch"], "tune": {k: best[k] for k in ("ll", "ev", "kl", "agree", "mse", "mq") if k in best}, "test": test}
    if adv:
        row["adv_sd"] = adv.sd
    if "p" in o:
        row["test"]["ll"], row["test"]["ev"] = ll_ev(o["p"], te.y)
        fit = np.sort(np.random.default_rng(0).choice(tr.n, min(tr.n, 100_000), replace=False))
        row["last"] = {k: state["curve"][-1].get(k) for k in ("epoch", "ll", "ev")}
        with torch.no_grad():
            model.eval()
            p = np.concatenate([to_p(win_logit(model.net, model.z(tr, fit[i:i + 16384], torch.from_numpy(fit[i:i + 16384]).to(st.dev), False), cfg["loss"]), cfg["loss"]).cpu().numpy()
                                for i in range(0, len(fit), 16384)])
        row["fit"] = dict(zip(("ll", "ev"), ll_ev(p, tr.y[fit])))
    if "agree" in o:
        row["test"]["kl"], row["test"]["agree"] = float(o["kl"].mean()), float(o["agree"].mean())
    (OUT / "preds").mkdir(exist_ok=True)
    tmp = OUT / "preds" / f"{cfg['name']}.tmp.npz"
    np.savez(tmp, **{k: v.astype(np.float16) if k == "kl" else v for k, v in o.items()})
    os.replace(tmp, OUT / "preds" / f"{cfg['name']}.npz")
    if cfg["save"]:
        (OUT / "nets").mkdir(exist_ok=True)
        half = lambda v: v.half() if v.dtype == torch.float32 else v
        torch.save({"cfg": cfg, "model": {k: half(v).cpu() for k, v in best_sd.items() if k not in ("net.ent_x", "net.obs_scale")}}, OUT / "nets" / f"{cfg['name']}.pt")
    row["curve"] = [{k: (round(v, 5) if isinstance(v, float) else v) for k, v in c.items()} for c in state["curve"]]
    if ck.exists():
        ck.unlink()
    return row


def rows_done() -> dict:
    f = OUT / "results.jsonl"
    return {r["cfg"]["name"]: r for r in map(json.loads, f.read_text().splitlines())} if f.exists() else {}


def cmd_run(a):
    batch = json.loads(Path(a.batch).read_text())
    done = rows_done()
    todo = [{**CFG, **c} for c in batch if c["name"] not in done]
    bad = {k for c in batch for k in c} - set(CFG) - {"name"}
    assert not bad, f"unknown settings {bad}"
    assert len({c["name"] for c in batch}) == len(batch), "names repeat"
    print(f"{len(batch)} configurations, {len(todo)} to do", flush=True)
    st, deadline = on_device(a), time.time() + a.minutes * 60
    todo.sort(key=lambda c: (c["games"], c["seed"], c["task"] != "value"))  # fewest reloads
    for c in todo:
        if STOP["now"] or time.time() > deadline:
            break
        print(f"{time.strftime('%T')} {c['name']}", flush=True)
        row = train(st, c, deadline)
        if row is None:
            break
        with open(OUT / "results.jsonl", "a") as f:
            f.write(json.dumps(row) + "\n")
        fmt = lambda d: " ".join(f"{k} {v:.4f}" for k, v in d.items())
        print(f"  best epoch {row['best_epoch']} of {row['curve'][-1]['epoch']}  tune {fmt(row['tune'])}  test {fmt(row['test'])}"
              f"  fit {fmt(row.get('fit', {}))}  {row['params'] / 1e6:.2f}M  {row['secs']} s  {memory()}", flush=True)
        torch.mps.empty_cache()
    left = len(todo) - sum(c["name"] in rows_done() for c in todo)
    print(f"{left} left" if left else "batch finished", flush=True)


def load_saved(st: Study, name: str):
    """-> (config, model) of a run with save=1."""
    s = torch.load(OUT / "nets" / f"{name}.pt", map_location="cpu", weights_only=False)
    m = make({**CFG, **s["cfg"]}, st.spec, st.dev)
    miss = m.load_state_dict(s["model"], strict=False)
    assert not miss.unexpected_keys and set(miss.missing_keys) <= {"net.ent_x", "net.obs_scale"}, miss
    return {**CFG, **s["cfg"]}, m


def memory() -> str:
    """This process's memory as macOS counts it (GPU buffers included)."""
    import subprocess
    try:
        o = subprocess.run(["footprint", "-p", str(os.getpid())], capture_output=True, text=True, timeout=20).stdout
        return " ".join(re.findall(r"(?:Footprint|phys_footprint(?:_peak)?): [^ ]+ [KMG]B", o)[:3])
    except (OSError, subprocess.SubprocessError):
        return "?"


def on_device(a) -> Study:
    dev = torch.device(a.device)
    if a.device == "mps":
        torch.mps.set_per_process_memory_fraction(0.2)
    torch.set_num_threads(2)
    return Study(dev)


def cmd_base(a):
    """Reference nets on the test games: c08's own value head, and older
    checkpoints' policies (their KL from c08 next to their known strength)."""
    st = on_device(a)
    (OUT / "preds").mkdir(parents=True, exist_ok=True)
    out = json.loads((OUT / "base.json").read_text()) if (OUT / "base.json").exists() else {}
    te = st.games("test", policy=True)
    tt = st.teacher(te)
    p = te.extra["c08_p"]
    np.savez(OUT / "preds/c08.npz", p=p)
    np.savez(OUT / "test.npz", y=te.y, game=te.game, turn=te.turn, kind=te.kind, mover=te.mover, life=te.life, nlegal=te.nlegal)
    out["c08"] = dict(zip(("ll", "ev"), ll_ev(p, te.y)), n=te.n, games=len(te.games))
    starts = te.legal.off[:-1]
    top = lambda x: np.array([x[i:j].argmax() for i, j in zip(starts, te.legal.off[1:])])
    c08_top = top(tt.flat)
    for k in a.nets or [1950, 1900, 1810, 1660, 1500, 1050, 410, 0]:
        nm = f"i{int(k):05d}"
        if nm in out:
            continue
        lp, p = policy_of(load_net(RUN / f"nets/{nm}.safetensors", st.spec, st.dev), te)
        kl, ag = np.add.reduceat(np.exp(tt.flat) * (tt.flat - lp), starts), top(lp) == c08_top
        np.savez(OUT / f"preds/{nm}.npz", p=p, kl=kl.astype(np.float16), agree=ag)
        out[nm] = {**dict(zip(("ll", "ev"), ll_ev(p, te.y))), "kl": float(kl.mean()), "agree": float(ag.mean())}
        print(nm, out[nm], flush=True)
        (OUT / "base.json").write_text(json.dumps(out, indent=1))
    (OUT / "base.json").write_text(json.dumps(out, indent=1))
    print(json.dumps(out["c08"]))


def cmd_roll(a):
    """The value of saved nets on the games with rollout labels."""
    st = on_device(a)
    (OUT / "preds-roll").mkdir(parents=True, exist_ok=True)
    g = st.games("roll", policy=True)
    if not (OUT / "roll.npz").exists():
        lp = st.teacher(g)
        p = g.extra["c08_p"]
        rows, q, err = rollouts(g, lp.flat, p)
        ok = err < 0.02
        print(f"rollout labels: {len(rows)}, lattice error max {err[ok].max():.1e}, unusable {(~ok).sum()}", flush=True)
        np.savez(OUT / "preds-roll/c08.npz", p=p)
        np.savez(OUT / "roll.npz", y=g.y, game=g.game, turn=g.turn, kind=g.kind, mover=g.mover, life=g.life, nlegal=g.nlegal, roll_rows=rows[ok], roll_q=q[ok])
    for n in a.names or [f.stem for f in sorted((OUT / "nets").glob("*.pt"))]:
        if STOP["now"]:
            break
        f = OUT / "preds-roll" / f"{n}.npz"
        if f.exists():
            continue
        cfg, m = load_saved(st, n)
        if cfg["task"] == "distil":
            continue
        p = predict(m, {**cfg, "task": "value"}, g)["p"]
        np.savez(f, p=p)
        print(n, ll_ev(p, g.y), flush=True)


class Paired:
    """Paired comparisons of saved predictions: games are resampled whole."""

    def __init__(self, where: str = "test", reps: int = 2000):
        self.dir = OUT / {"test": "preds", "roll": "preds-roll"}[where]
        self.t = dict(np.load(OUT / f"{where}.npz"))
        _, g = np.unique(self.t["game"], return_inverse=True)
        self.g, self.G = g, g.max() + 1
        self.w = np.random.default_rng(7).multinomial(self.G, np.full(self.G, 1 / self.G), size=reps).astype(np.float64)

    def load(self, name: str) -> dict:
        return dict(np.load(self.dir / f"{name}.npz"))

    def sums(self, x: np.ndarray, rows=None) -> np.ndarray:
        g = self.g if rows is None else self.g[rows]
        return np.bincount(g, x, self.G)

    def mean(self, x: np.ndarray, rows=None):
        """Mean over decisions of x -> (value, bootstrap replicates)."""
        s, n = self.sums(x, rows), self.sums(np.ones(len(x)), rows)
        with np.errstate(all="ignore"):  # macOS's matmul raises false alarms
            b = (self.w @ s) / (self.w @ n)
        assert np.isfinite(b).all()
        return s.sum() / n.sum(), b

    def stat(self, name: str, what: str, rows=None):
        o, y = self.load(name), self.t["y"]
        pick = (lambda a: a) if rows is None else (lambda a: a[rows])
        if what in ("kl", "agree"):
            return self.mean(pick(o[what]).astype(np.float64), rows)
        p, y = np.clip(pick(o["p"]).astype(np.float64), 1e-4, 1 - 1e-4), pick(y)
        if what == "ll":
            t = (y + 1) / 2
            return self.mean(-(t * np.log(p) + (1 - t) * np.log(1 - p)), rows)
        e = y - (2 * p - 1)  # ev: 1 - Var(error) / Var(result)
        (m1, b1), (m2, b2), (m3, b3), (m4, b4) = (self.mean(x, rows) for x in (e, e * e, y, y * y))
        return 1 - (m2 - m1 ** 2) / (m4 - m3 ** 2), 1 - (b2 - b1 ** 2) / (b4 - b3 ** 2)


def ci(b) -> tuple[float, float]:
    return tuple(np.percentile(b, [2.5, 97.5]))


def cmd_compare(a):
    P = Paired(a.where)
    whats = ("ll", "ev") if a.what == "value" else ("kl", "agree")
    ref = {w: P.stat(a.ref, w) for w in whats}
    print(f"{P.G} games, {len(P.g)} decisions; differences are NAME - {a.ref}, 95% by resampling games")
    for n in [a.ref] + a.names:
        out = [f"{n:32s}"]
        for w in whats:
            v, b = P.stat(n, w)
            lo, hi = ci(b)
            out.append(f"{w} {v:.4f} [{lo:.4f}, {hi:.4f}]")
            if n != a.ref:
                d = b - ref[w][1]
                out.append(f"diff {v - ref[w][0]:+.4f} [{ci(d)[0]:+.4f}, {ci(d)[1]:+.4f}]")
        print("  ".join(out))


def cmd_where(a):
    """Where one net's value is better than another's: by game turn and by
    kind of decision."""
    P = Paired(a.where)
    kinds = load_spec()["kind_names"]
    cuts = [("turn %d-%d" % (lo, hi - 1), (P.t["turn"] >= lo) & (P.t["turn"] < hi)) for lo, hi in ((0, 3), (3, 6), (6, 9), (9, 13), (13, 256))]
    cuts += [(k, P.t["kind"] == i) for i, k in enumerate(kinds)]
    print(f"EV of each net, and the log-loss of NAME - {a.ref} with its 95% interval")
    for label, m in cuts:
        rows = np.flatnonzero(m)
        ref, rb = P.stat(a.ref, "ll", rows)
        out = [f"{label:12s} {len(rows) / len(m):5.1%}  {a.ref} {P.stat(a.ref, 'ev', rows)[0]:.3f}"]
        for n in a.names:
            v, b = P.stat(n, "ll", rows)
            lo, hi = ci(b - rb)
            out.append(f"{n} {P.stat(n, 'ev', rows)[0]:.3f} ({v - ref:+.4f} [{lo:+.4f}, {hi:+.4f}])")
        print("  ".join(out))


def cmd_ceiling(a):
    """How much of the result is knowable, and how much of that each net knows.

    q = mean result (-1..1) of n playouts from a decision; t = its true mean.
    Var(t) = Var(q) - E[(1 - q^2) / (n - 1)]: the explained variance a perfect
    value would reach (for someone who knows the opponent's remaining cards
    but not their order: the playouts deal those out again). For a net's value
    v: E[(v - t)^2] = E[(v - q)^2] - E[(1 - q^2) / (n - 1)]."""
    P = Paired("roll")
    r, q = P.t["roll_rows"], P.t["roll_q"].astype(np.float64)
    noise = (1 - q ** 2) / (ROLL_SIMS - 1)
    y = P.t["y"][r].astype(np.float64)
    m = lambda x: P.mean(x, r)
    fmt = lambda vb, f="{:.3f}": f.format(vb[0]) + " [" + ", ".join(f.format(x) for x in ci(vb[1])) + "]"
    (q1, bq1), (q2, bq2), (nz, bnz), (yq, byq), (y1, by1) = m(q), m(q * q), m(noise), m(y * q), m(y)
    know, bknow = q2 - q1 ** 2 - nz, bq2 - bq1 ** 2 - bnz
    print(f"{len(r)} decisions with playouts in {len(np.unique(P.g[r]))} games")
    print("knowable share of the result, Var(true mean)      ", fmt((know, bknow)))
    cov, bcov = yq - y1 * q1, byq - by1 * bq1
    print("the same from the games' own results, Cov(y, q)^2/Var ", fmt((cov ** 2 / know, bcov ** 2 / bknow)))
    for n in a.names or [f.stem for f in sorted(P.dir.glob("*.npz"))]:
        v = 2 * P.load(n)["p"][r].astype(np.float64) - 1
        (e2, be2), (e1, be1) = m((v - q) ** 2), m(v - q)
        mse, bmse = e2 - nz - e1 ** 2, be2 - bnz - be1 ** 2
        ev = P.stat(n, "ev")
        print(f"{n:28s} EV on results {fmt(ev)}   share of the knowable {fmt((1 - mse / know, 1 - bmse / bknow))}   rms error in P(win) {np.sqrt(max(mse, 0)) / 2:.3f}")


def cmd_export(a):
    a.device = "cpu"
    cfg, m = load_saved(on_device(a), a.name)
    assert cfg["inputs"] in ("full", "ents") and cfg["arch"] == "mlp", "the Rust net has no such inputs"
    m.float()
    export(m.net, Path(a.out), f"net study {a.name}")
    print(a.out)


def cmd_table(a):
    keys = a.by.split(",")
    for n, r in sorted(rows_done().items(), key=lambda x: [str(x[1]["cfg"][k]).rjust(8) for k in keys]):
        if re.search(a.like, n):
            c = r["cfg"]
            print(f"{n:34s} " + " ".join(f"{k}={c[k]}" for k in keys) + f"  ep {r['best_epoch']:.2f}  "
                  + " ".join(f"{k} {v:.4f}" for k, v in r["test"].items()) + f"  tune " + " ".join(f"{v:.4f}" for v in r["tune"].values())
                  + (f"  fit ev {r['fit']['ev']:.3f}" if "fit" in r else "") + f"  {r['params'] / 1e6:.2f}M {r['secs']} s")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run"); r.add_argument("--batch", required=True); r.add_argument("--minutes", type=float, default=14)
    b = sub.add_parser("base"); b.add_argument("nets", nargs="*")
    e = sub.add_parser("export"); e.add_argument("name"); e.add_argument("out")
    o = sub.add_parser("roll"); o.add_argument("names", nargs="*")
    c = sub.add_parser("compare"); c.add_argument("ref"); c.add_argument("names", nargs="+")
    c.add_argument("--where", default="test", choices=["test", "roll"]); c.add_argument("--what", default="value", choices=["value", "policy"])
    g = sub.add_parser("ceiling"); g.add_argument("names", nargs="*")
    w = sub.add_parser("where"); w.add_argument("ref"); w.add_argument("names", nargs="+"); w.add_argument("--where", default="test", choices=["test", "roll"])
    t = sub.add_parser("table"); t.add_argument("--like", default=""); t.add_argument("--by", default="games,width,blocks,seed")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    OUT.mkdir(parents=True, exist_ok=True)
    {"run": cmd_run, "base": cmd_base, "roll": cmd_roll, "export": cmd_export, "compare": cmd_compare, "ceiling": cmd_ceiling, "where": cmd_where, "table": cmd_table}[a.cmd](a)


if __name__ == "__main__":
    main()
