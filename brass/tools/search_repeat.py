#!/usr/bin/env python3
"""Does the search make the same choice twice on the same position?

Collects the same self-play games of 4p-b i2603 (moves sampled from the net)
several times, changing only the search's random seed or its simulations, and
compares the searches' best moves position by position. What matters is the
turns where a search departs from the net's top move: does another search
depart to the same move?

Finished collections are kept in --out and skipped on a rerun.
Run with rs/train/.venv/bin/python.
"""
import argparse, json, subprocess, sys, time
from pathlib import Path

import numpy as np
import torch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "selfplay/train"))
from model import Net  # noqa: E402
from ppo import init_weights  # noqa: E402
from shards import Ragged, load_iteration  # noqa: E402

BIN = str(ROOT / "brass/ai/target/release/brass-sp")
INITS = ROOT / "brass/data.nosync/inits"
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--games", type=int, default=80)
ap.add_argument("--settings", default="16:4:4,64:4:2,256:4:2", help="SIMS:K:REPEATS,...")
ap.add_argument("--out", default="brass/data.nosync/bench/search-repeat")
a = ap.parse_args()
out = ROOT / a.out
out.mkdir(parents=True, exist_ok=True)
spec = json.loads(subprocess.run([BIN, "spec"], capture_output=True, text=True, check=True).stdout)
ref, best, conf = None, {}, {}
for s in a.settings.split(","):
    sims, k, reps = map(int, s.split(":"))
    for seed in range(1, reps + 1):
        d = out / f"g{a.games}-s{sims}-k{k}-r{seed}"
        if not (d / "done").exists():
            t = time.time()
            subprocess.run([BIN, "collect", "--net", str(INITS / "4p-b-i2603.safetensors"), "--out", str(d), "--games", str(a.games),
                            "--players", "4", "--threads", "12", "--seed", "91",
                            "--search", f"sims={sims},k={k},turns=10,play=net,seed={seed}"], check=True, stdout=subprocess.DEVNULL)
            print(f"{d.name}: {time.time() - t:.0f} s", flush=True)
        b = load_iteration(d, spec)
        if ref is None:
            ref = b
            off = np.concatenate([[0], np.cumsum(b["nlegal"])])
            ix = np.nonzero(b["hastgt"])[0]
        assert np.array_equal(b["legal"], ref["legal"]) and np.array_equal(b["act"], ref["act"]), f"{d.name}: different games"
        tg = [b["target"][off[i]:off[i + 1]] for i in ix]
        best.setdefault((sims, k), []).append(np.array([t.argmax() for t in tg]))
        conf.setdefault((sims, k), []).append(np.array([t.max() for t in tg]) >= 0.9)

# The net's own top move at each searched position.
sd, arch = init_weights(str(INITS / "4p-b-i2603.state.pt"))
net = Net(spec, width=arch["width"], blocks=arch["blocks"], head=arch["head"], residual=arch["residual"])
net.load_state_dict(sd, strict=False)
net.eval()
legal = Ragged(ref["legal"].astype(np.int64), ref["nlegal"])
af = Ragged(ref["afeat"], ref["nlegal"]) if "afeat" in ref else None
top = []
with torch.no_grad():
    for rows in np.array_split(ix, max(1, len(ix) // 2048)):
        f, row, col, L = legal.take(rows)
        ids = np.zeros((len(rows), L), np.int64); ids[row, col] = f
        mask = np.zeros((len(rows), L), bool); mask[row, col] = True
        z, *_ = net(torch.from_numpy(ref["obs"][rows]), None, torch.from_numpy(ref["base"][rows]))
        act = None if af is None else tuple(torch.from_numpy(x) for x in (af.take(rows)[0], row, col))
        top.append(net.policy_logits(z, torch.from_numpy(ids), torch.from_numpy(mask), act).argmax(1).numpy())
top = np.concatenate(top)

print(f"\n{len(ix)} positions. 'departs' = best move is not the net's top move.")
print(f"{'search A':>10} {'search B':>10} {'same move':>10} {'A departs':>10} | when A departs, B picks: {'same':>6} {'net top':>8} {'third':>6} | A confident: {'departs':>8} {'same':>6}")
keys = list(best)
for ka in keys:
    for kb in keys:
        rows = []
        for i, x in enumerate(best[ka]):
            for j, y in enumerate(best[kb]):
                if ka == kb and i == j:
                    continue
                dep = x != top
                c = dep & conf[ka][i]
                rows.append([(x == y).mean(), dep.mean(), (y == x)[dep].mean(), (y == top)[dep].mean(),
                             ((y != x) & (y != top))[dep].mean(), c.sum() / conf[ka][i].sum(), (y == x)[c].mean()])
        if rows:
            m = np.mean(rows, 0)
            print(f"{ka[0]:>10} {kb[0]:>10} {m[0]:>10.1%} {m[1]:>10.1%} | {'':>24} {m[2]:>6.1%} {m[3]:>8.1%} {m[4]:>6.1%} | {'':>12} {m[5]:>8.1%} {m[6]:>6.1%}")
