#!/usr/bin/env python3
"""Train the Wingspan network on self-play records.

    train.py --replay DIR [DIR ...] --out WORKDIR --steps N
             [--init PREV.pt] [--batch 512] [--lr 1e-3] [--window 1500000]
             [--width 256] [--blocks 4] [--beta 0.3] [--temp 8]

Resumable and interruptible: the full training state (model, optimizer, step,
RNG) is written atomically to WORKDIR/train_state.pt every --ckpt-every steps
and on Ctrl-C/SIGTERM; rerunning the same command continues from it. The
finished model is WORKDIR/final.pt (written last, atomically), which is what
`export.py` and the next generation's `--init` read. Losses go to
WORKDIR/loss.jsonl, one line per --log-every steps, including held-out losses
on games whose uid % 20 == 0 (never trained on).

Experiment flags (IMPROVEMENT-PLAN.md; every default is the old behaviour,
same RNG consumption, same loss.jsonl):
  --drop-mode plain|rescale|random   F1 card-dropout scaling (default plain)
  --value-per-game 0|1               V1(a) value/score loss weighted 1/records_in_game
  --value-positions K                V1(a) only K positions per game (by uid hash) train value/score
  --early-floor F                    early stopping from step F*steps (default 0.25)
  --early-metric total|per-head      per-head: among checkpoints whose val value loss is within
                                     --per-head-tol (0.01) of the best, the lowest val policy loss
  --val-games N                      early-stopping split = all records of N held-out games
  --test-dir DIR [--test-games N]    final weights evaluated on DIR -> WORKDIR/test.json
  --window-games N                   window = newest N games instead of --window records (F3)
  --reservoir DIR --reservoir-share X|A:B   F3: share X of every batch from the reservoir dirs
                                     (A:B = linear from A to B over this run's steps)
  --steps-per-record R               steps = ceil(R * records in the newest replay dir / batch)
  --init-seed S                      seed torch before a fresh init (default -1: torch's default)
  --device cpu|mps                   where the model, batches and losses live (default cpu).
                                     mps = Apple GPU: batches are still assembled in numpy on
                                     the CPU, card dropout masks still drawn from the CPU torch
                                     RNG (same draws as a cpu run), then moved to the GPU.
                                     Everything written to disk (train_state.pt, best.pt,
                                     perhead/, final.pt) holds CPU tensors, so a run can be
                                     resumed on either device and export.py works unchanged.
                                     mps is not bit-identical to cpu (float reduction order;
                                     on mps AdamW is the fused kernel and gradient clipping
                                     computes the norm as sqrt(sum g^2): torch's vector_norm
                                     is ~15x slower there on the card table). Each step's batch
                                     is copied without waiting and at most 2 steps are queued
                                     ahead of the GPU; training stats stay on the GPU until the
                                     log line, so a step has no host sync.
  --prefetch N                       N>0: assemble the next batches in a background thread
                                     while the current step runs, reading the records (page
                                     faults on the memory-mapped shards, mostly disk waits)
                                     with N threads: the same batches in the same order (one
                                     thread owns the batch RNG; the saved RNG state is the one
                                     after the last batch trained on, so resume matches).
                                     Default 0 (serial, as before). With mps, reading records
                                     is the bottleneck: use e.g. --prefetch 8.
Resolved arguments, derived sizes and provenance go to WORKDIR/args.json.

Losses (TRAINING.md §3.2):
  policy  cross-entropy to the root visit distribution, over the legal steps;
          V1(b): records with zero total visits (value-only records, selfplay
          --value-only K) are left out of the policy loss/entropy/accuracy
          means and kept for value/score. Without such records this is the
          old computation, bit for bit (no flag needed)
  value   cross-entropy to the utility share u = (1-beta)*win + beta*softmax(score/temp)
          over the seats in the game (relative seats; the value head is a softmax)
  score   0.25 * MSE of final score / 100 (auxiliary)
"""

from __future__ import annotations

import argparse
import json
import math
import os
import queue
import signal
import sys
import threading
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import WingspanNet  # noqa: E402
from replay import Window, count_records, splitmix64  # noqa: E402

STOP = {"n": 0}


def _on_signal(sig, _frame):
    STOP["n"] += 1
    if STOP["n"] >= 2:
        raise KeyboardInterrupt
    print(f"\ntrain: signal {sig}, saving and exiting at the next step (again to abort)", flush=True)


def atomic_save(obj, path: Path):
    tmp = path.with_suffix(path.suffix + f".tmp{os.getpid()}")
    torch.save(obj, tmp)
    with open(tmp, "rb") as f:
        os.fsync(f.fileno())
    os.replace(tmp, path)


def to_torch(b: dict):
    return (torch.from_numpy(np.ascontiguousarray(b["dense"])),
            torch.from_numpy(b["cards"]))


def model_device(model) -> torch.device:
    return next(model.parameters()).device


def to_cpu(obj):
    """A copy of a (nested) state dict with every tensor on the CPU, for
    saving a non-CPU run (--device mps) so the files load anywhere."""
    if isinstance(obj, torch.Tensor):
        return obj.detach().cpu()
    if isinstance(obj, dict):
        return {k: to_cpu(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return type(obj)(to_cpu(v) for v in obj)
    return obj


def make_opt(model, a, dev):
    if dev.type == "cpu":
        return torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=a.wd)
    # Same update rule, one fused kernel (the per-tensor loop is slow on mps).
    return torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=a.wd, fused=True)


def clip_grads(model, max_norm: float, dev):
    """clip_grad_norm_(model.parameters(), max_norm). Off the CPU the total
    norm is sqrt(sum of g*g sums): equal up to rounding, and on mps much
    faster than vector_norm on the 25k x 256 card table."""
    if dev.type == "cpu":
        return torch.nn.utils.clip_grad_norm_(model.parameters(), max_norm)
    grads = [p.grad for p in model.parameters() if p.grad is not None]
    total = torch.stack([(g * g).sum() for g in grads]).sum().sqrt()
    coef = (max_norm / (total + 1e-6)).clamp(max=1.0)
    for g in grads:
        g.mul_(coef)
    return total


class InFlight:
    """--device mps: lets the host queue up to `depth` training steps ahead
    of the GPU. add(cpu_tensors) after queuing a step records an event and
    keeps that step's non_blocking copy sources alive until the event has
    completed (the copies read them in place); with more than `depth` steps
    queued it waits for the oldest."""

    def __init__(self, depth: int = 2):
        self.depth, self.q = depth, []

    def add(self, srcs: list):
        ev = torch.mps.Event()
        ev.record()
        self.q.append((ev, srcs))
        while len(self.q) > self.depth:
            self.q.pop(0)[0].synchronize()


class Prefetch:
    """--prefetch 1: a daemon thread runs make(k) for k = start, start+1, ...
    in order (it alone touches the batch RNG) and queues (batch, rng state
    after it). get(k) returns batch k; rng_state() is the RNG state after the
    last batch handed out, i.e. what a serial run's RNG would be now."""

    def __init__(self, make, rng, start: int, stop: int, depth: int = 3):
        self.q: queue.Queue = queue.Queue(maxsize=depth)
        self.state = rng.bit_generator.state
        self.next = start

        def work():
            try:
                for k in range(start, stop):
                    b = make(k)
                    self.q.put((k, b, rng.bit_generator.state, None))
            except BaseException as e:  # surfaced in get()
                self.q.put((None, None, None, e))
        threading.Thread(target=work, daemon=True).start()

    def get(self, k: int):
        kk, b, st, err = self.q.get()
        if err is not None:
            raise err
        assert kk == k == self.next, (kk, k, self.next)
        self.next += 1
        self.state = st
        return b

    def rng_state(self):
        return self.state


def utility_target(b: dict, beta: float, temp: float, value_q: float = 0.0) -> torch.Tensor:
    n = b["n_players"]
    seats = np.arange(5)[None, :] < n[:, None]
    sc = np.where(seats, b["score"], -1e9)
    sc = sc - sc.max(axis=1, keepdims=True)
    soft = np.exp(sc / temp) * seats
    soft = soft / soft.sum(axis=1, keepdims=True)
    u = (1 - beta) * b["win"] + beta * soft
    if value_q > 0:
        # --value-q: blend the outcome with the search's root value for the
        # mover (relative seat 0, same utility). The other seats share the
        # rest in the outcome's proportions (uniform if the outcome gives
        # them nothing). Records with no search value (sims 0) keep the outcome.
        q = np.clip(b["root_value"].astype(np.float64), 0.0, 1.0)
        rest = u[:, 1:] * seats[:, 1:]
        rs = rest.sum(axis=1, keepdims=True)
        uni = seats[:, 1:] / np.maximum(seats[:, 1:].sum(axis=1, keepdims=True), 1)
        share = np.where(rs > 1e-9, rest / np.maximum(rs, 1e-9), uni)
        qv = np.concatenate([q[:, None], (1 - q)[:, None] * share], axis=1)
        has = (b["sims"] > 0)[:, None] if "sims" in b else np.ones((len(q), 1), bool)
        u = np.where(has, (1 - value_q) * u + value_q * qv, u)
    return torch.from_numpy(u.astype(np.float32)), torch.from_numpy(seats)


def value_selected(b: dict, k: int) -> np.ndarray:
    """--value-positions: whether each record is one of the k positions of its
    game that train the value/score heads. Deterministic in (uid, ply): the k
    plies of a game with the smallest splitmix64(splitmix64(uid) ^ ply)."""
    n = b["n_in_game"]
    ply = b["ply"]
    j = np.arange(int(n.max()), dtype=np.uint64)
    h = splitmix64(splitmix64(b["uid"])[:, None] ^ j[None, :])
    hp = h[np.arange(len(ply)), ply]
    valid = np.arange(len(j))[None, :] < n[:, None]
    rank = ((h < hp[:, None]) & valid).sum(axis=1)
    return rank < k


def value_weights(b: dict, per_game: bool, positions: int) -> torch.Tensor | None:
    """Per-record weights of the value/score losses (None = plain mean)."""
    if not per_game and positions <= 0:
        return None
    n = b["n_in_game"].astype(np.float64)
    w = np.ones(len(n))
    if positions > 0:
        w = value_selected(b, positions).astype(np.float64)
        n = np.minimum(n, positions)
    if per_game:
        w = w / np.maximum(n, 1)
    return torch.from_numpy(w.astype(np.float32))


def losses(model, b: dict, beta: float, temp: float, card_drop: float = 0.0, value_weight: float = 1.0,
           drop_mode: str = "plain", value_per_game: bool = False, value_positions: int = 0,
           card_scale: float = 1.0, counts: dict | None = None, lazy_stats: bool = False,
           keep: list | None = None, value_q: float = 0.0):
    """card_scale != 1 (eval only, ab_train's F1 size check): every card
    embedding row is multiplied by it. counts, if a dict, receives
    "policy_rows": the records whose policy target has visits (V1(b)).
    lazy_stats (training loop, off the CPU only): stats are returned as a
    device tensor in STAT_KEYS order instead of a dict of floats, so the step
    needs no device->host sync. keep (off the CPU only): the batch is copied
    to the device without waiting (non_blocking) and its CPU tensors are
    appended to `keep`; the caller keeps them alive until the step's work
    has finished (InFlight)."""
    dense, cards = to_torch(b)
    cw = None
    if card_scale != 1.0:
        if model.training:
            raise ValueError("card_scale is an evaluation-only option")
        cw = torch.full(cards.shape, float(card_scale))
    if card_drop > 0 and model.training:
        # Regularizer: hide a random subset of card rows. A game's set of card
        # identities is a fingerprint the value head otherwise memorizes.
        if drop_mode == "plain":
            cards = cards.masked_fill(torch.rand(cards.shape) < card_drop, model.n_card_rows)
        elif drop_mode == "rescale":
            # F1: survivors scaled by 1/(1-p), so the summed card embedding has
            # the same expectation as at inference (no dropout).
            cards = cards.masked_fill(torch.rand(cards.shape) < card_drop, model.n_card_rows)
            cw = torch.full(cards.shape, 1.0 / (1.0 - card_drop))
        elif drop_mode == "random":
            p = torch.rand(cards.shape[0], 1) * card_drop
            cards = cards.masked_fill(torch.rand(cards.shape) < p, model.n_card_rows)
            cw = (1.0 / (1.0 - p)).expand(cards.shape).contiguous()
        else:
            raise ValueError(f"drop_mode {drop_mode!r}")
    pid = torch.from_numpy(b["pol_id"])
    pmask = torch.from_numpy(b["pol_mask"])
    pol_n = torch.from_numpy(b["pol_n"])
    # The blended target trains only: held-out losses stay against the outcome.
    u, seats = utility_target(b, beta, temp, value_q if model.training else 0.0)
    st = torch.from_numpy(b["score"])
    vw = value_weights(b, value_per_game, value_positions) if model.training else None
    dev = model_device(model)
    if dev.type != "cpu":
        # --device: the batch is built (and card dropout drawn) on the CPU as
        # for a cpu run, then moved in one go, before any compute is queued:
        # an mps host->device copy waits for all queued work.
        src = [t for t in (dense, cards, pid, pmask, pol_n, u, seats, st, cw, vw) if t is not None]
        nb = keep is not None
        if nb:
            keep.extend(src)
        dense, cards, pid, pmask, pol_n, u, seats, st = (
            t.to(dev, non_blocking=nb) for t in (dense, cards, pid, pmask, pol_n, u, seats, st))
        cw, vw = (None if t is None else t.to(dev, non_blocking=nb) for t in (cw, vw))
    logits, vlog, spred = model(dense, cards) if cw is None else model(dense, cards, card_weight=cw)
    # Policy over the listed legal steps.
    pn = pol_n * pmask
    target = pn / pn.sum(dim=1, keepdim=True).clamp(min=1e-9)
    lg = logits.gather(1, pid).masked_fill(~pmask, -1e9)
    logp = F.log_softmax(lg, dim=1)
    has_pol = pn.sum(dim=1) > 0
    if dev.type == "cpu":
        n_pol = int(has_pol.sum())
    else:
        # The same count from the numpy batch: no device sync mid-step.
        n_pol = int(((b["pol_n"] * b["pol_mask"]).sum(axis=1) > 0).sum())
    if n_pol == len(has_pol):
        # Every record has a policy target: exactly the old computation.
        pol = -(target * logp).sum(dim=1).mean()
        ent = -(target * torch.log(target.clamp(min=1e-12))).sum(dim=1).mean()
        acc = (lg.argmax(dim=1) == target.argmax(dim=1)).float().mean()
    else:
        # V1(b): value-only records (selfplay --value-only, zero visits) carry
        # no policy target; the policy loss/entropy/accuracy are means over the
        # records that do (0 when none do). Value and score keep every record.
        hp = has_pol.float()
        d = max(n_pol, 1)
        pol = (-(target * logp).sum(dim=1) * hp).sum() / d
        ent = (-(target * torch.log(target.clamp(min=1e-12))).sum(dim=1) * hp).sum() / d
        acc = ((lg.argmax(dim=1) == target.argmax(dim=1)).float() * hp).sum() / d
    if counts is not None:
        counts["policy_rows"] = n_pol
    # Value: softmax over seats in the game.
    vl = F.log_softmax(vlog.masked_fill(~seats, -1e9), dim=1)
    st = st / 100.0
    if vw is None:
        val = -(u * vl.masked_fill(~seats, 0)).sum(dim=1).mean()
        vent = -(u * torch.log(u.clamp(min=1e-12))).sum(dim=1).mean()
        # Score: auxiliary regression.
        sc = (((spred - st) ** 2) * seats).sum() / seats.sum()
    else:
        # V1(a): each game's records share one outcome; weight them so a game
        # counts once (value_per_game) and/or only k positions count.
        wsum = vw.sum().clamp(min=1e-9)
        val = (vw * -(u * vl.masked_fill(~seats, 0)).sum(dim=1)).sum() / wsum
        vent = (vw * -(u * torch.log(u.clamp(min=1e-12))).sum(dim=1)).sum() / wsum
        sc = (vw * (((spred - st) ** 2) * seats).sum(dim=1)).sum() / (vw * seats.sum(dim=1)).sum().clamp(min=1e-9)
    total = pol + value_weight * val + 0.25 * sc
    if dev.type == "cpu":
        stats = {"loss": total.item(), "policy": pol.item(), "policy_entropy": ent.item(),
                 "policy_acc": acc.item(), "value": val.item(), "value_entropy": vent.item(),
                 "score_mse": sc.item()}
    else:
        # One device->host copy instead of seven (each .item() is a sync),
        # or none (lazy_stats: the caller sums the tensors and copies at log time).
        vec = torch.stack([total, pol, ent, acc, val, vent, sc]).detach().float()
        stats = vec if lazy_stats else dict(zip(STAT_KEYS, vec.cpu().tolist()))
    return total, stats


STAT_KEYS = ("loss", "policy", "policy_entropy", "policy_acc", "value", "value_entropy", "score_mse")


POLICY_STATS = ("policy", "policy_entropy", "policy_acc")


def evaluate(model, win: Window, idx: np.ndarray, beta: float, temp: float, chunk: int = 2048,
             card_scale: float = 1.0) -> dict:
    """Losses over the records win[idx] (all of them, in chunks), unweighted
    means as in `losses` in eval mode. Adds `records`, `games` and
    `value_uniform` (mean ln(players): the CE of a uniform value head).
    Policy statistics are means over the records with a policy target (V1(b):
    value-only records have none); with none excluded this is the plain mean.
    `policy_records` is added only when some records were excluded."""
    model.eval()
    sums: dict[str, float] = {}
    n_rec = 0
    n_seat = 0
    n_pol = 0
    vu = 0.0
    uids = set()
    with torch.no_grad():
        for i in range(0, len(idx), chunk):
            b = win.parse(win.rows(idx[i:i + chunk]))
            cnt: dict = {}
            _, st = losses(model, b, beta, temp, card_scale=card_scale, counts=cnt)
            k = b["batch"]
            kp = cnt["policy_rows"]
            ns = int(b["n_players"].sum())
            for kk, v in st.items():
                sums[kk] = sums.get(kk, 0.0) + v * (ns if kk == "score_mse" else kp if kk in POLICY_STATS else k)
            n_rec += k
            n_seat += ns
            n_pol += kp
            vu += float(np.log(b["n_players"]).sum())
            uids.update(b["uid"].tolist())
    out = {kk: v / max(1, n_seat if kk == "score_mse" else n_pol if kk in POLICY_STATS else n_rec)
           for kk, v in sums.items()}
    if out:
        out["loss"] = out["policy"] + out["value"] + 0.25 * out["score_mse"]
    out["value_uniform"] = vu / max(1, n_rec)
    out["records"] = n_rec
    out["games"] = len(uids)
    if n_pol != n_rec:
        out["policy_records"] = n_pol
    return out


def test_eval(model, dirs: list, beta: float, temp: float, n_games: int = 0, card_scale: float = 1.0,
              uids=None) -> dict:
    """The held-out TEST metrics (never used for selection) over every record
    of `dirs`, or of `n_games` games picked by uid hash. Keys as panel.py's
    "test" block. card_scale: every card embedding row times this (ab_train's
    F1 size check; 1 = inference). uids: only the games with these uids, among
    the ones picked (the low-overlap subset, replay.low_overlap_games)."""
    tw = Window([Path(d) for d in dirs], 1 << 62)
    e = tw.schema["encoder"]
    if (e["d_dense"], e["n_card_rows"], e["n_actions"]) != (model.d_dense, model.n_card_rows, model.n_actions):
        raise SystemExit(f"{dirs}: encoder geometry differs from the model's")
    if uids is None:
        idx = tw.game_rows(tw.pick_games(n_games, holdout=None)) if n_games > 0 else np.arange(tw.n)
    else:
        sel = tw.pick_games(n_games, holdout=None)
        keep = np.isin(tw.game_uid[sel], np.array(sorted(int(u) for u in uids), dtype=np.uint64))
        idx = tw.game_rows(sel[keep])
    r = evaluate(model, tw, idx, beta, temp, card_scale=card_scale)
    out = {"policy_ce": r.get("policy"), "value_ce": r.get("value"), "value_ce_uniform": r["value_uniform"],
           "score_mse": r.get("score_mse"), "policy_acc": r.get("policy_acc"),
           "policy_entropy": r.get("policy_entropy"), "value_entropy": r.get("value_entropy"),
           "loss": r.get("loss"), "games": r["games"], "records": r["records"]}
    if "policy_records" in r:
        out["policy_records"] = r["policy_records"]
    return out


class PerHead:
    """--early-metric per-head. Final weights: among checkpoints (from the
    floor on) whose val value loss is within `tol` of the best val value loss,
    the one with the lowest val policy loss. (Merging a policy-best trunk with
    value-best heads is unsound: the heads read the trunk's features.)

    Only checkpoints that can still be chosen are kept on disk: not dominated
    in (policy, value) by another, and within tol of the best value so far
    (the best only falls, so a checkpoint outside it never returns). The index
    is WORKDIR/perhead/index.json, written after each checkpoint file."""

    def __init__(self, d: Path, tol: float):
        self.d = d
        self.tol = tol
        d.mkdir(parents=True, exist_ok=True)
        self.ix = d / "index.json"
        self.entries: list[dict] = []
        if self.ix.exists():
            self.entries = [e for e in json.loads(self.ix.read_text()) if (d / e["file"]).exists()]

    def add(self, step: int, pol: float, val: float, weights: dict):
        f = f"step{step:07d}.pt"
        atomic_save({"model": weights, "step": step, "val_policy": pol, "val_value": val}, self.d / f)
        es = [e for e in self.entries if e["step"] != step] + [{"step": step, "policy": pol, "value": val, "file": f}]
        best = min(e["value"] for e in es)

        def dominated(e):
            return any(o is not e and o["policy"] <= e["policy"] and o["value"] <= e["value"]
                       and (o["policy"] < e["policy"] or o["value"] < e["value"]) for o in es)
        keep = [e for e in es if e["value"] <= best + self.tol and not dominated(e)]
        tmp = self.ix.with_suffix(".tmp")
        tmp.write_text(json.dumps(keep))
        os.replace(tmp, self.ix)
        kept = {e["file"] for e in keep}
        for e in es:
            if e["file"] not in kept:
                try:
                    (self.d / e["file"]).unlink()
                except OSError:
                    pass
        self.entries = keep

    def selected(self) -> dict | None:
        if not self.entries:
            return None
        return min(self.entries, key=lambda e: (e["policy"], e["value"], e["step"]))


def parse_share(s: str | None) -> tuple[float, float]:
    if not s:
        return 0.0, 0.0
    if ":" in s:
        a, b = s.split(":", 1)
        return float(a), float(b)
    return float(s), float(s)


def write_json(path: Path, obj):
    tmp = path.with_suffix(path.suffix + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(obj, indent=1, default=str))
    os.replace(tmp, path)


def provenance() -> dict:
    try:
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
        from explog import provenance as pv  # noqa: E402
        return pv()
    except Exception as e:  # never fail a training run over bookkeeping
        return {"error": repr(e)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--replay", nargs="+", required=True, help="replay dirs, newest first")
    ap.add_argument("--out", required=True)
    ap.add_argument("--steps", type=int, default=1000)
    ap.add_argument("--init", default=None, help="warm start from a final.pt")
    ap.add_argument("--batch", type=int, default=512)
    ap.add_argument("--lr", type=float, default=1e-3)
    ap.add_argument("--wd", type=float, default=1e-4)
    ap.add_argument("--card-drop", type=float, default=0.0)
    ap.add_argument("--value-weight", type=float, default=1.0)
    ap.add_argument("--window", type=int, default=1_500_000)
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=4)
    ap.add_argument("--beta", type=float, default=0.3)
    ap.add_argument("--temp", type=float, default=8.0)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--log-every", type=int, default=50)
    ap.add_argument("--ckpt-every", type=int, default=200)
    ap.add_argument("--keep-best", type=int, default=1,
                    help="1: final.pt holds the weights with the best held-out loss (early stopping)")
    # Experiment flags (defaults = the old behaviour).
    ap.add_argument("--drop-mode", choices=["plain", "rescale", "random"], default="plain")
    ap.add_argument("--value-per-game", type=int, choices=[0, 1], default=0)
    ap.add_argument("--value-positions", type=int, default=0)
    ap.add_argument("--value-q", type=float, default=0.0,
                    help="value target = (1-q)*outcome + q*search root value (training only)")
    ap.add_argument("--early-floor", type=float, default=0.25)
    ap.add_argument("--early-metric", choices=["total", "per-head"], default="total")
    ap.add_argument("--per-head-tol", type=float, default=0.01)
    ap.add_argument("--val-games", type=int, default=0)
    ap.add_argument("--test-dir", nargs="+", default=None)
    ap.add_argument("--test-games", type=int, default=0, help="0: every test game")
    ap.add_argument("--window-games", type=int, default=0)
    ap.add_argument("--reservoir", action="extend", nargs="+", default=None)
    ap.add_argument("--reservoir-share", default=None, help="X, or A:B linear over this run's steps")
    ap.add_argument("--steps-per-record", type=float, default=0.0)
    ap.add_argument("--init-seed", type=int, default=-1,
                    help=">=0: torch.manual_seed before init (paired seeds) and torch RNG kept across resumes")
    ap.add_argument("--device", choices=["cpu", "mps"], default="cpu",
                    help="mps: model, batches and losses on the Apple GPU; files on disk stay CPU tensors")
    ap.add_argument("--prefetch", type=int, default=0,
                    help="N>0: build the next batches in a background thread, reading records with N threads "
                         "(same batches, same order)")
    a = ap.parse_args()
    if a.device == "mps" and not torch.backends.mps.is_available():
        raise SystemExit("train: --device mps but torch.backends.mps.is_available() is False")
    dev = torch.device(a.device)

    torch.set_num_threads(a.threads)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    final = out / "final.pt"
    test_path = out / "test.json"
    if final.exists():
        if a.test_dir and not test_path.exists():
            fin = torch.load(final, weights_only=False, map_location="cpu")
            model = WingspanNet(fin["schema"], **fin["arch"])
            model.load_state_dict(fin["model"])
            model.to(dev)
            print(f"train: {final} exists; evaluating it on {a.test_dir}", flush=True)
            write_json(test_path, {"test": test_eval(model, a.test_dir, a.beta, a.temp, a.test_games),
                                   "step": fin["step"], "test_dir": a.test_dir, "test_games": a.test_games})
            return 0
        print(f"train: {final} exists; nothing to do")
        return 0
    signal.signal(signal.SIGINT, _on_signal)
    signal.signal(signal.SIGTERM, _on_signal)

    win = Window([Path(d) for d in a.replay], a.window, max_games=a.window_games)
    print(f"train: window {win.n} records from {len(win.maps)} shards in {len(a.replay)} dirs", flush=True)
    res = None
    share0, share1 = parse_share(a.reservoir_share)
    if a.reservoir and max(share0, share1) > 0:
        res = Window([Path(d) for d in a.reservoir], 1 << 62)
        if res.schema != win.schema:
            raise SystemExit("reservoir schema differs from the replay schema")
        print(f"train: reservoir {res.n} records ({len(res.games)} games), share {share0}->{share1}", flush=True)
    derived = {"window_records": win.n, "window_games": len(win.games), "window_shards": len(win.maps)}
    if res is not None:
        derived.update(reservoir_records=res.n, reservoir_games=len(res.games))
    if a.steps_per_record > 0:
        new = count_records(Path(a.replay[0]))
        a.steps = max(1, math.ceil(a.steps_per_record * new / a.batch))
        derived["new_records"] = new
        print(f"train: {new} new records x {a.steps_per_record} / batch {a.batch} -> {a.steps} steps", flush=True)

    state_path = out / "train_state.pt"
    if state_path.exists():
        st = torch.load(state_path, weights_only=False, map_location="cpu")
        arch = st["arch"]
        model = WingspanNet(win.schema, **arch)
        model.load_state_dict(st["model"])
        model.to(dev)
        opt = make_opt(model, a, dev)
        opt.load_state_dict(st["opt"])
        step = st["step"]
        rng = np.random.default_rng()
        rng.bit_generator.state = st["rng"]
        if a.init_seed >= 0 and "torch_rng" in st:
            torch.set_rng_state(st["torch_rng"])
        print(f"train: resuming at step {step}/{a.steps}", flush=True)
    else:
        if a.init_seed >= 0:
            torch.manual_seed(a.init_seed)
        if a.init:
            st = torch.load(a.init, weights_only=False, map_location="cpu")
            model = WingspanNet(win.schema, **st["arch"])
            model.load_state_dict(st["model"])
            print(f"train: warm start from {a.init}", flush=True)
        else:
            model = WingspanNet(win.schema, width=a.width, blocks=a.blocks)
            print(f"train: fresh net width {a.width} blocks {a.blocks}", flush=True)
        # Built (and initialized) on the CPU, so an mps run starts from the
        # same weights as a cpu run with the same --init-seed.
        model.to(dev)
        opt = make_opt(model, a, dev)
        step = 0
        rng = np.random.default_rng(a.seed)
    n_params = sum(p.numel() for p in model.parameters())
    print(f"train: {n_params/1e6:.2f}M parameters" + (f" on {a.device}" if a.device != "cpu" else ""), flush=True)

    def weights_now() -> dict:
        # On the CPU the live state dict, as before; otherwise a CPU copy.
        return model.state_dict() if dev.type == "cpu" else to_cpu(model.state_dict())

    # Held-out batch, fixed for the whole run (and across resumes).
    val_idx = None
    if a.val_games > 0:
        sel = win.pick_games(a.val_games, holdout=True)
        val_idx = win.game_rows(sel)
        if len(sel) < a.val_games:
            print(f"train: only {len(sel)} held-out games in the window (asked {a.val_games})", flush=True)
        derived.update(val_games=int(len(sel)), val_records=int(len(val_idx)))
        print(f"train: val split {len(sel)} games, {len(val_idx)} records", flush=True)
        hold = None
        if len(val_idx) == 0:
            # Too little data for a whole-game split (tiny runs): fall back to
            # the default held-out sample rather than failing.
            print("train: no held-out games; falling back to the 2048-record holdout", flush=True)
            derived.update(val_fallback=True)
            val_idx = None
            hold = win.sample(np.random.default_rng(12345), 2048, holdout=True)
    else:
        hold = win.sample(np.random.default_rng(12345), 2048, holdout=True)

    def val_losses():
        if val_idx is not None:
            r = evaluate(model, win, val_idx, a.beta, a.temp)
            return {k: r[k] for k in ("loss", "policy", "policy_entropy", "policy_acc", "value",
                                      "value_entropy", "score_mse")}
        model.eval()
        with torch.no_grad():
            _, hs = losses(model, hold, a.beta, a.temp)
        return hs

    def lr_at(k):
        # Linear warmup, cosine to 10%.
        warm = min(100, a.steps // 10 + 1)
        if k < warm:
            return a.lr * (k + 1) / warm
        p = (k - warm) / max(1, a.steps - warm)
        return a.lr * (0.1 + 0.9 * 0.5 * (1 + math.cos(math.pi * p)))

    def save():
        atomic_save({"model": weights_now(), "opt": opt.state_dict() if dev.type == "cpu" else to_cpu(opt.state_dict()),
                     "step": step,
                     "rng": pre.rng_state() if pre is not None else rng.bit_generator.state,
                     "torch_rng": torch.get_rng_state(),
                     "arch": model.arch(), "args": vars(a)}, state_path)

    # Early-stopping floor: a.steps // 4 at the default, exactly as before.
    floor = a.steps // 4 if a.early_floor == 0.25 else int(math.floor(a.steps * a.early_floor))
    best_path = out / "best.pt"
    best = {"loss": float("inf"), "step": 0}
    if best_path.exists():
        b0 = torch.load(best_path, weights_only=False, map_location="cpu")
        best = {"loss": b0["val_loss"], "step": b0["step"]}
    perhead = PerHead(out / "perhead", a.per_head_tol) if a.keep_best and a.early_metric == "per-head" else None

    args_path = out / "args.json"
    prev = json.loads(args_path.read_text()) if args_path.exists() else None
    info = {"args": vars(a), "derived": derived, "argv": sys.argv, "when": time.strftime("%Y-%m-%d %H:%M:%S"),
            "start_step": step, "provenance": provenance()}
    if prev is not None:
        info["previous_starts"] = prev.get("previous_starts", []) + [
            {k: prev.get(k) for k in ("when", "start_step", "provenance", "argv")}]
    write_json(args_path, info)

    def batch_at(k):
        if res is None:
            return win.sample(rng, a.batch)
        share = share0 + (share1 - share0) * k / max(1, a.steps)
        n_res = int(round(share * a.batch))
        if n_res <= 0:
            return win.sample(rng, a.batch)
        rows = np.concatenate([win.sample_rows(rng, a.batch - n_res), res.sample_rows(rng, n_res)])
        return win.parse(rows)

    pre = None
    if a.prefetch > 0:
        win.set_io_threads(a.prefetch)
        if res is not None:
            res.set_io_threads(a.prefetch)
        pre = Prefetch(batch_at, rng, step, a.steps)
    log = open(out / "loss.jsonl", "a")
    t0 = time.time()
    run = {}
    run_t = None  # lazy_stats sums (off the CPU)
    flight = InFlight() if dev.type == "mps" else None
    try:
        while step < a.steps:
            if STOP["n"]:
                save()
                print(f"train: saved at step {step}; rerun to continue", flush=True)
                return 130
            for g in opt.param_groups:
                g["lr"] = lr_at(step)
            model.train()
            b = pre.get(step) if pre is not None else batch_at(step)
            keep = [] if flight is not None else None
            loss, stats = losses(model, b, a.beta, a.temp, a.card_drop, a.value_weight,
                                 a.drop_mode, bool(a.value_per_game), a.value_positions,
                                 lazy_stats=dev.type != "cpu", keep=keep, value_q=a.value_q)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            clip_grads(model, 5.0, dev)
            opt.step()
            if flight is not None:
                flight.add(keep)
            step += 1
            if isinstance(stats, torch.Tensor):
                run_t = stats if run_t is None else run_t + stats
            else:
                for k, v in stats.items():
                    run[k] = run.get(k, 0.0) + v
            if step % a.log_every == 0 or step == a.steps:
                k = a.log_every if step % a.log_every == 0 else step % a.log_every
                row = {"step": step, "lr": lr_at(step - 1), "t": round(time.time() - t0, 1)}
                if run_t is not None:
                    run = dict(zip(STAT_KEYS, run_t.cpu().tolist()))
                    run_t = None
                row.update({f"train_{kk}": round(v / k, 5) for kk, v in run.items()})
                run = {}
                hs = val_losses()
                row.update({f"val_{kk}": round(v, 5) for kk, v in hs.items()})
                # Early stopping: keep the weights with the best held-out loss.
                # Only from --early-floor (25%) of the run on: with a warm start the
                # held-out loss is often lowest after a few dozen steps, and stopping
                # there would leave each generation barely trained on its new games.
                if perhead is not None:
                    if step >= floor:
                        perhead.add(step, hs["policy"], hs["value"], weights_now())
                    sel = perhead.selected()
                    row["best_step"] = sel["step"] if sel else 0
                else:
                    if a.keep_best and step >= floor and hs["loss"] < best["loss"]:
                        best["loss"] = hs["loss"]
                        best["step"] = step
                        atomic_save({"model": weights_now(), "step": step, "val_loss": hs["loss"]}, best_path)
                    row["best_step"] = best["step"]
                log.write(json.dumps(row) + "\n")
                log.flush()
                print(f"  step {step:6d}  loss {row['train_loss']:.4f}  val {row['val_loss']:.4f}  "
                      f"pol {row['val_policy']:.3f} (ent {row['val_policy_entropy']:.3f}, acc {row['val_policy_acc']:.2f})  "
                      f"val {row['val_value']:.4f} (ent {row['val_value_entropy']:.4f})  "
                      f"score {row['val_score_mse']:.4f}  {row['t']:.0f}s", flush=True)
            if step % a.ckpt_every == 0:
                save()
    except KeyboardInterrupt:
        print("train: aborted (state from the last checkpoint is on disk)", flush=True)
        return 130
    save()
    weights, at = weights_now(), step
    if perhead is not None:
        sel = perhead.selected()
        if sel is not None:
            weights, at = torch.load(out / "perhead" / sel["file"], weights_only=False,
                                     map_location="cpu")["model"], sel["step"]
    elif a.keep_best and best_path.exists():
        bst = torch.load(best_path, weights_only=False, map_location="cpu")
        weights, at = bst["model"], bst["step"]
    atomic_save({"model": weights, "arch": model.arch(), "step": at,
                 "args": vars(a), "schema": win.schema}, final)
    print(f"train: done, {final} (weights from step {at})", flush=True)
    if a.test_dir:
        model.load_state_dict(weights)
        t = test_eval(model, a.test_dir, a.beta, a.temp, a.test_games)
        write_json(test_path, {"test": t, "step": at, "test_dir": a.test_dir, "test_games": a.test_games})
        print(f"train: test {t['records']} records: policy CE {t['policy_ce']:.4f} acc {t['policy_acc']:.3f}  "
              f"value CE {t['value_ce']:.4f} (uniform {t['value_ce_uniform']:.4f})  -> {test_path}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
