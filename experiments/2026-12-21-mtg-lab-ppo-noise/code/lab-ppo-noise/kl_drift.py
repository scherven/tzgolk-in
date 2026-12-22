# Copied verbatim from mtg/data.nosync/lab/ppo-noise/kl_drift.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How far apart the run's checkpoints are, as policies and as weights, against
the number of iterations between them (states: c08 self-play)."""
import json, sys
from pathlib import Path
import numpy as np
REPO = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(REPO / "mtg/tools"))
from ppo_noise import *  # noqa
from safetensors.torch import load_file

dev = device()
its = [0, 50, 100, 200, 300, 400, 600, 800, 1000] + list(range(1060, 1961, 50)) + [1950, 1940, 1930, 1960]
its = sorted(set(i for i in its if (RUN / f"nets/i{i:05d}.safetensors").exists()))
m = load_net(str(RUN / "nets/i01960.safetensors"), dev)
ch = Chunk(REPO / "mtg/data.nosync/lab/sp-c08/c000", m.spec, dev)
rows = np.sort(np.random.default_rng(3).choice(ch.n, 16384, replace=False))
L, W = [], []
for i in its:
    m.load_state_dict(load_file(str(RUN / f"nets/i{i:05d}.safetensors")), strict=False)
    out = []
    with torch.no_grad():
        for k in range(0, len(rows), 4096):
            lp, mask, _ = ch.fwd(m, rows[k:k + 4096])
            out.append(lp[mask].cpu())
        W.append(torch.cat([p.reshape(-1) for _, p in policy_params(m)]).cpu().numpy())
    L.append(torch.cat(out).numpy().astype(np.float64))
L, W = np.stack(L), np.stack(W)
n = len(rows)
P = np.exp(L)
KL = np.array([[(P[a] * (L[a] - L[b])).sum() / n for b in range(len(its))] for a in range(len(its))])
G = (W.astype(np.float64) ** 2).sum(1)
Wd = np.sqrt(np.maximum(0, G[:, None] + G[None] - 2 * (W @ W.T.astype(np.float64))))
# top action agreement
cnt = ch.b["nlegal"][rows]; row = np.repeat(np.arange(n), cnt)
top = []
for l in L:
    mx = np.full(n, -1e9); np.maximum.at(mx, row, l)
    first = np.full(n, -1); idx = np.flatnonzero(l == mx[row]); first[row[idx][::-1]] = idx[::-1]
    top.append(first)
top = np.stack(top)
ag = (top[:, None] == top[None]).mean(2)
ent = -(P * L).sum(1) / n
np.savez(REPO / "mtg/data.nosync/lab/ppo-noise/kl_drift.npz", its=its, KL=KL, W=Wd, agree=ag, ent=ent)
print("entropy", dict(zip(its, ent.round(3))))
print("KL(c08||i), KL(i||c08), weights, top-move agreement with c08")
for k, i in enumerate(its):
    print(i, KL[-1, k].round(4), KL[k, -1].round(4), Wd[-1, k].round(1), ag[-1, k].round(3))
late = [k for k, i in enumerate(its) if i >= 1060]
by = {}
for a in late:
    for b in late:
        if b > a:
            by.setdefault(round((its[b] - its[a]) / 50) * 50, []).append((KL[a, b], KL[b, a], Wd[a, b] ** 2, ag[a, b]))
print("late pairs: gap, KL(a||b), KL(b||a), |dw|^2, agreement, KL/gap*1000")
for g in sorted(by):
    x = np.mean(by[g], 0)
    print(g, len(by[g]), x[0].round(4), x[1].round(4), x[2].round(0), x[3].round(3), (1000 * x[:2].mean() / max(g, 10)).round(3))
