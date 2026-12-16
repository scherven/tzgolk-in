#!/usr/bin/env python3
"""Offline check of search distillation: can the net learn the search's moves?

1. Collect --games games of 4p-b i2603 self-play with every turn decision
   searched (the moves themselves are sampled from the net), in chunks.
2. From i2603, train copies toward the search's best move on the confident
   rows, with KL to the original policy on every row without a target.
   Runs (--runs NAME=LABEL:TRAIN_GAMES:LR,...): LABEL is `search`, or `self`,
   a control whose target is the move the net sampled (no new information, so
   any loss of strength is the optimiser's doing).
3. On held-out games (the last 10%), before and after each epoch:
     dep   where the search confidently departs from the start net's top
           move: share of those where the net now plays the search's move
     away  where the search confidently agrees with the start net: share
           where the net now plays something else
     ce    cross-entropy to the search's move, confident rows
     kl    drift from the start net on the rows without a target
4. Each trained net, 1 vs 3 x 4p-a and 1 vs 3 x 4p-b i2603, in the arena.

Finished chunks, nets and matches are kept in --out and skipped on a rerun
(Ctrl-C loses at most one chunk or one training run).
Run with rs/train/.venv/bin/python.
"""
import argparse, json, subprocess, sys, time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "selfplay/train"))
from model import Net, export  # noqa: E402
from ppo import init_weights  # noqa: E402
from shards import Ragged, concat_iterations, load_iteration  # noqa: E402

BIN = str(ROOT / "brass/ai/target/release/brass-sp")
INITS = ROOT / "brass/data.nosync/inits"
START = INITS / "4p-b-i2603.safetensors"
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--games", type=int, default=2000)
ap.add_argument("--chunk", type=int, default=200)
ap.add_argument("--sims", type=int, default=64)
ap.add_argument("--runs", default="s400=search:400:1e-4,s1800=search:1800:1e-4,s1800-fast=search:1800:3e-4,self1800=self:1800:1e-4")
ap.add_argument("--deals", type=int, default=4000)
ap.add_argument("--epochs", type=int, default=3)
ap.add_argument("--conf", type=float, default=0.9)
ap.add_argument("--out", default="brass/data.nosync/bench/distill-probe64")
a = ap.parse_args()
out = ROOT / a.out
out.mkdir(parents=True, exist_ok=True)

chunks = []
for c in range(a.games // a.chunk):
    d = out / f"c{a.chunk}-{c:02d}"
    chunks.append(d)
    if not (d / "done").exists():
        t = time.time()
        subprocess.run([BIN, "collect", "--net", str(START), "--out", str(d), "--games", str(a.chunk), "--players", "4",
                        "--threads", "12", "--seed", str(7700 + c), "--search", f"sims={a.sims},k=4,turns=10,play=net"],
                       check=True, stdout=subprocess.DEVNULL)
        print(f"chunk {c + 1}/{a.games // a.chunk}: {a.chunk} games in {time.time() - t:.0f} s", flush=True)

spec = json.loads(subprocess.run([BIN, "spec"], capture_output=True, text=True, check=True).stdout)
parts = [load_iteration(d, spec) for d in chunks]
game = np.concatenate([p["game"] + i * a.chunk for i, p in enumerate(parts)])
b = concat_iterations(parts)
n = len(b["act"])
assert len(game) == n
legal, af = Ragged(b["legal"].astype(np.int64), b["nlegal"]), Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
off = legal.off[:-1]
has = b["hastgt"].astype(bool)
tmax = np.maximum.reduceat(b["target"], off)
best = np.zeros(n, np.int64)
for i in np.nonzero(has)[0]:
    best[i] = b["target"][off[i]:off[i] + b["nlegal"][i]].argmax()
use = has & (tmax >= a.conf)
n_held = a.games // 10
held = np.nonzero(game >= a.games - n_held)[0]
dev = "mps" if torch.backends.mps.is_available() else "cpu"


def fwd(model, rows):
    ids_f, row, col, L = legal.take(rows)
    ids = np.zeros((len(rows), L), np.int64); ids[row, col] = ids_f
    mask = np.zeros((len(rows), L), bool); mask[row, col] = True
    z, *_ = model(torch.from_numpy(b["obs"][rows]).to(dev), None, torch.from_numpy(b["base"][rows]).to(dev))
    act = None
    if af is not None:
        act = tuple(torch.from_numpy(x).to(dev) for x in (af.take(rows)[0], row, col))
    mask = torch.from_numpy(mask).to(dev)
    return F.log_softmax(model.policy_logits(z, torch.from_numpy(ids).to(dev), mask, act), 1), mask


def fresh():
    sd, arch = init_weights(str(INITS / "4p-b-i2603.state.pt"))
    m = Net(spec, width=arch["width"], blocks=arch["blocks"], head=arch["head"], residual=arch["residual"]).to(dev)
    m.load_state_dict(sd, strict=False)
    return m


base = fresh().eval()


@torch.no_grad()
def check(m):
    dep, away, ce, kl = [], [], [], []
    for rows in np.array_split(held, max(1, len(held) // 4096)):
        lp, mask = fwd(m, rows)
        lp0, _ = fwd(base, rows)
        k = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1).cpu().numpy()
        now, top = lp.argmax(1).cpu().numpy(), lp0.argmax(1).cpu().numpy()
        u, s = use[rows], best[rows]
        dep.append((now == s)[u & (s != top)])
        away.append((now != s)[u & (s == top)])
        ce.append(-lp.gather(1, torch.from_numpy(s).to(dev)[:, None])[:, 0].cpu().numpy()[u])
        kl.append(k[~u])
    return "  ".join(f"{k} {np.concatenate(v).mean():.4f}" for k, v in (("dep", dep), ("away", away), ("ce", ce), ("kl", kl))) + f"  ({sum(map(len, dep))} departures)"


print(f"{n} decisions, {int(has.sum())} searched, {int(use.sum())} confident; {n_held} games held out", flush=True)
print(f"start: {check(base)}", flush=True)


def arena(agent, name):
    for foil, fp in (("4p-a", INITS / "league/4p-a-i2720.safetensors"), ("4p-b", START)):
        if agent == START and fp == START:
            continue
        f = out / f"{name}-vs-{foil}-{a.deals}.json"
        if not f.exists():
            f.write_text(subprocess.run([BIN, "arena", "--a", f"net:{agent}", "--b", f"net:{fp}", "--deals", str(a.deals), "--players", "4",
                                         "--threads", "12", "--seed", "31", "--quiet"], capture_output=True, text=True, check=True).stdout)
        r = json.loads(f.read_text())
        print(f"{name} vs 3 x {foil}: {r['margin']:+.2f} ± {r['margin_ci95']:.2f}", flush=True)


arena(START, "start")
for run in a.runs.split(","):
    name, (label, games, lr) = run.split("=")[0], run.split("=")[1].split(":")
    games = int(games)
    assert games <= a.games - n_held, f"{name}: only {a.games - n_held} training games"
    lab_all = best if label == "search" else b["act"]
    net_f = out / f"{name}.safetensors"
    if not net_f.exists():
        torch.manual_seed(0); rng = np.random.default_rng(0)
        m = fresh(); opt = torch.optim.Adam(m.parameters(), lr=float(lr))
        tr = np.nonzero(game < games)[0]
        for ep in range(a.epochs):
            p = rng.permutation(tr)
            for i in range(0, len(p), 4096):
                rows = p[i:i + 4096]
                lp, mask = fwd(m, rows)
                with torch.no_grad():
                    lp0, _ = fwd(base, rows)
                u = torch.from_numpy(use[rows]).to(dev)
                lab = torch.from_numpy(np.where(use[rows], lab_all[rows], 0)).to(dev)
                ce = -lp.gather(1, lab[:, None])[:, 0]
                kl = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1)
                loss = torch.where(u, ce, kl).mean()
                opt.zero_grad(); loss.backward()
                torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step()
            print(f"{name} epoch {ep + 1}: {check(m)}", flush=True)
        export(m, net_f)
    arena(net_f, name)
