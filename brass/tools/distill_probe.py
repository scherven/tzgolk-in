#!/usr/bin/env python3
"""Offline check of search distillation: is it the targets or the optimiser?

1. Collect --games games of 4p-b i2603 self-play with every turn decision
   searched (the moves themselves are sampled from the net).
2. From i2603, train copies on 90% of the games, with KL to the original
   policy on every row that has no target:
     search   cross-entropy to the search's best move (confident rows)
     self     the same rows, but the target is the move the net sampled:
              carries no new information, so any loss of strength is the
              optimiser's doing
3. On the held-out 10%: agreement with the search and cross-entropy, before
   and after. Then 1 vs 3 x 4p-a in the arena.

Finished steps are kept in --out and skipped on a rerun.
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
from shards import Ragged, load_iteration  # noqa: E402

BIN = str(ROOT / "brass/ai/target/release/brass-sp")
INITS = ROOT / "brass/data.nosync/inits"
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--games", type=int, default=400)
ap.add_argument("--deals", type=int, default=300)
ap.add_argument("--epochs", type=int, default=3)
ap.add_argument("--lr", type=float, default=1e-4)
ap.add_argument("--conf", type=float, default=0.9)
ap.add_argument("--out", default="brass/data.nosync/bench/distill-probe")
a = ap.parse_args()
out = ROOT / a.out
out.mkdir(parents=True, exist_ok=True)
data = out / f"games-{a.games}"
if not (data / "done").exists():
    t = time.time()
    subprocess.run([BIN, "collect", "--net", str(INITS / "4p-b-i2603.safetensors"), "--out", str(data), "--games", str(a.games),
                    "--players", "4", "--threads", "12", "--seed", "77", "--search", "sims=16,k=4,turns=10,play=net"],
                   check=True, stdout=subprocess.DEVNULL)
    print(f"collected {a.games} games in {time.time() - t:.0f} s", flush=True)

spec = json.loads(subprocess.run([BIN, "spec"], capture_output=True, text=True, check=True).stdout)
b = load_iteration(data, spec)
n = len(b["act"])
legal, tgt, af = Ragged(b["legal"].astype(np.int64), b["nlegal"]), Ragged(b["target"], b["nlegal"]), Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
off = legal.off[:-1]
tmax = np.maximum.reduceat(b["target"], off)
first = np.empty(n, np.int64)
for i in np.nonzero(b["hastgt"])[0]:
    first[i] = b["target"][off[i]:off[i] + b["nlegal"][i]].argmax()
use = b["hastgt"] & (b["nlegal"] > 1) & (tmax >= a.conf)
held = b["game"] % 10 == 0
dev = "mps" if torch.backends.mps.is_available() else "cpu"
print(f"{n} decisions, {int(b['hastgt'].sum())} searched, {int(use.sum())} used (confident); "
      f"net's sampled move = search's best on {np.mean(b['act'][use] == first[use]):.1%} of them", flush=True)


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


@torch.no_grad()
def check(m, base):
    """Held-out: agreement and cross-entropy with the search, KL from the start net on the other rows."""
    hit, ce, kl = [], [], []
    for rows in np.array_split(np.nonzero(held)[0], max(1, held.sum() // 4096)):
        lp, mask = fwd(m, rows)
        lp0, _ = fwd(base, rows)
        k = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1).cpu().numpy()
        u = use[rows]
        kl.append(k[~u])
        l = lp.cpu().numpy()
        hit.append(l.argmax(1)[u] == first[rows][u])
        ce.append(-l[np.arange(len(rows)), np.where(u, first[rows], 0)][u])
    return {"agree": float(np.concatenate(hit).mean()), "ce": float(np.concatenate(ce).mean()), "kl_rest": float(np.concatenate(kl).mean())}


base = fresh().eval()
print("start   held-out", {k: round(v, 3) for k, v in check(base, base).items()}, flush=True)
for name, label in (("search", first), ("self", b["act"])):
    net_f, res_f = out / f"{name}.safetensors", out / f"{name}.json"
    if not net_f.exists():
        torch.manual_seed(0); rng = np.random.default_rng(0)
        m = fresh(); opt = torch.optim.Adam(m.parameters(), lr=a.lr)
        tr = np.nonzero(~held)[0]
        for ep in range(a.epochs):
            p = rng.permutation(tr)
            for i in range(0, len(p), 4096):
                rows = p[i:i + 4096]
                lp, mask = fwd(m, rows)
                with torch.no_grad():
                    lp0, _ = fwd(base, rows)
                u = torch.from_numpy(use[rows]).to(dev)
                lab = torch.from_numpy(np.where(use[rows], label[rows], 0)).to(dev)
                ce = -lp.gather(1, lab[:, None])[:, 0]
                kl = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1)
                loss = torch.where(u, ce, kl).mean()
                opt.zero_grad(); loss.backward()
                torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step()
            print(f"{name:7s} epoch {ep + 1} held-out", {k: round(v, 3) for k, v in check(m, base).items()}, flush=True)
        export(m, net_f)
    if not res_f.exists():
        p = subprocess.run([BIN, "arena", "--a", f"net:{net_f}", "--b", f"net:{INITS}/league/4p-a-i2720.safetensors", "--deals", str(a.deals),
                            "--players", "4", "--threads", "12", "--seed", "31", "--quiet"], capture_output=True, text=True, check=True)
        res_f.write_text(p.stdout)
    r = json.loads(res_f.read_text())
    print(f"{name:7s} vs 3 x 4p-a: {r['margin']:+.2f} ± {r['margin_ci95']:.2f}", flush=True)
