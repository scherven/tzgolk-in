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

Losses (TRAINING.md §3.2):
  policy  cross-entropy to the root visit distribution, over the legal steps
  value   cross-entropy to the utility share u = (1-beta)*win + beta*softmax(score/temp)
          over the seats in the game (relative seats; the value head is a softmax)
  score   0.25 * MSE of final score / 100 (auxiliary)
"""

from __future__ import annotations

import argparse
import json
import math
import os
import signal
import sys
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import WingspanNet  # noqa: E402
from replay import Window  # noqa: E402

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


def utility_target(b: dict, beta: float, temp: float) -> torch.Tensor:
    n = b["n_players"]
    seats = np.arange(5)[None, :] < n[:, None]
    sc = np.where(seats, b["score"], -1e9)
    sc = sc - sc.max(axis=1, keepdims=True)
    soft = np.exp(sc / temp) * seats
    soft = soft / soft.sum(axis=1, keepdims=True)
    u = (1 - beta) * b["win"] + beta * soft
    return torch.from_numpy(u.astype(np.float32)), torch.from_numpy(seats)


def losses(model, b: dict, beta: float, temp: float, card_drop: float = 0.0, value_weight: float = 1.0):
    dense, cards = to_torch(b)
    if card_drop > 0 and model.training:
        # Regularizer: hide a random subset of card rows. A game's set of card
        # identities is a fingerprint the value head otherwise memorizes.
        cards = cards.masked_fill(torch.rand(cards.shape) < card_drop, model.n_card_rows)
    logits, vlog, spred = model(dense, cards)
    # Policy over the listed legal steps.
    pid = torch.from_numpy(b["pol_id"])
    pmask = torch.from_numpy(b["pol_mask"])
    pn = torch.from_numpy(b["pol_n"]) * pmask
    target = pn / pn.sum(dim=1, keepdim=True).clamp(min=1e-9)
    lg = logits.gather(1, pid).masked_fill(~pmask, -1e9)
    logp = F.log_softmax(lg, dim=1)
    pol = -(target * logp).sum(dim=1).mean()
    ent = -(target * torch.log(target.clamp(min=1e-12))).sum(dim=1).mean()
    acc = (lg.argmax(dim=1) == target.argmax(dim=1)).float().mean()
    # Value: softmax over seats in the game.
    u, seats = utility_target(b, beta, temp)
    vl = F.log_softmax(vlog.masked_fill(~seats, -1e9), dim=1)
    val = -(u * vl.masked_fill(~seats, 0)).sum(dim=1).mean()
    vent = -(u * torch.log(u.clamp(min=1e-12))).sum(dim=1).mean()
    # Score: auxiliary regression.
    st = torch.from_numpy(b["score"]) / 100.0
    sc = (((spred - st) ** 2) * seats).sum() / seats.sum()
    total = pol + value_weight * val + 0.25 * sc
    stats = {"loss": total.item(), "policy": pol.item(), "policy_entropy": ent.item(),
             "policy_acc": acc.item(), "value": val.item(), "value_entropy": vent.item(),
             "score_mse": sc.item()}
    return total, stats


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
    a = ap.parse_args()

    torch.set_num_threads(a.threads)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    final = out / "final.pt"
    if final.exists():
        print(f"train: {final} exists; nothing to do")
        return 0
    signal.signal(signal.SIGINT, _on_signal)
    signal.signal(signal.SIGTERM, _on_signal)

    win = Window([Path(d) for d in a.replay], a.window)
    print(f"train: window {win.n} records from {len(win.maps)} shards in {len(a.replay)} dirs", flush=True)

    state_path = out / "train_state.pt"
    if state_path.exists():
        st = torch.load(state_path, weights_only=False)
        arch = st["arch"]
        model = WingspanNet(win.schema, **arch)
        model.load_state_dict(st["model"])
        opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=a.wd)
        opt.load_state_dict(st["opt"])
        step = st["step"]
        rng = np.random.default_rng()
        rng.bit_generator.state = st["rng"]
        print(f"train: resuming at step {step}/{a.steps}", flush=True)
    else:
        if a.init:
            st = torch.load(a.init, weights_only=False)
            model = WingspanNet(win.schema, **st["arch"])
            model.load_state_dict(st["model"])
            print(f"train: warm start from {a.init}", flush=True)
        else:
            model = WingspanNet(win.schema, width=a.width, blocks=a.blocks)
            print(f"train: fresh net width {a.width} blocks {a.blocks}", flush=True)
        opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=a.wd)
        step = 0
        rng = np.random.default_rng(a.seed)
    n_params = sum(p.numel() for p in model.parameters())
    print(f"train: {n_params/1e6:.2f}M parameters", flush=True)

    # Held-out batch, fixed for the whole run (and across resumes).
    hold = win.sample(np.random.default_rng(12345), 2048, holdout=True)

    def lr_at(k):
        # Linear warmup, cosine to 10%.
        warm = min(100, a.steps // 10 + 1)
        if k < warm:
            return a.lr * (k + 1) / warm
        p = (k - warm) / max(1, a.steps - warm)
        return a.lr * (0.1 + 0.9 * 0.5 * (1 + math.cos(math.pi * p)))

    def save():
        atomic_save({"model": model.state_dict(), "opt": opt.state_dict(), "step": step,
                     "rng": rng.bit_generator.state, "arch": model.arch(), "args": vars(a)}, state_path)

    best_path = out / "best.pt"
    best = {"loss": float("inf"), "step": 0}
    if best_path.exists():
        b0 = torch.load(best_path, weights_only=False)
        best = {"loss": b0["val_loss"], "step": b0["step"]}
    log = open(out / "loss.jsonl", "a")
    t0 = time.time()
    run = {}
    try:
        while step < a.steps:
            if STOP["n"]:
                save()
                print(f"train: saved at step {step}; rerun to continue", flush=True)
                return 130
            for g in opt.param_groups:
                g["lr"] = lr_at(step)
            model.train()
            b = win.sample(rng, a.batch)
            loss, stats = losses(model, b, a.beta, a.temp, a.card_drop, a.value_weight)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 5.0)
            opt.step()
            step += 1
            for k, v in stats.items():
                run[k] = run.get(k, 0.0) + v
            if step % a.log_every == 0 or step == a.steps:
                k = a.log_every if step % a.log_every == 0 else step % a.log_every
                row = {"step": step, "lr": lr_at(step - 1), "t": round(time.time() - t0, 1)}
                row.update({f"train_{kk}": round(v / k, 5) for kk, v in run.items()})
                run = {}
                model.eval()
                with torch.no_grad():
                    _, hs = losses(model, hold, a.beta, a.temp)
                row.update({f"val_{kk}": round(v, 5) for kk, v in hs.items()})
                # Early stopping: keep the weights with the best held-out loss.
                # Only from 25% of the run on: with a warm start the held-out loss
                # is often lowest after a few dozen steps, and stopping there
                # would leave each generation barely trained on its new games.
                if a.keep_best and step >= a.steps // 4 and hs["loss"] < best["loss"]:
                    best["loss"] = hs["loss"]
                    best["step"] = step
                    atomic_save({"model": model.state_dict(), "step": step, "val_loss": hs["loss"]}, best_path)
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
    weights, at = model.state_dict(), step
    if a.keep_best and best_path.exists():
        bst = torch.load(best_path, weights_only=False)
        weights, at = bst["model"], bst["step"]
    atomic_save({"model": weights, "arch": model.arch(), "step": at,
                 "args": vars(a), "schema": win.schema}, final)
    print(f"train: done, {final} (weights from step {at})", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
