"""An action-value critic for ppo.py --qadv (experiments/2026-12-22-mtg-credit-action-critic).

What a decision's action is worth is fitted to the one-step change of the critic: d = V(the seat's next decision, or the
result) - V(now). A small net gives a residual r(s, a) per legal action, centred under the collecting policy, so the action
taken gets r(a) - sum_b pi(b|s) r(b). That number replaces the noisy one-step term in the advantage:

    A_t = Q_t - V_t + lam x [(V_t+1 or result) - Q_t + A_t+1],   Q_t = V_t + centred r of the action taken.

lam 0 is the action critic alone, lam 1 the result minus V as plain GAE at 1. The net judges an update's games BEFORE it is
trained on them (it has only seen earlier updates' games), so it can't hand back the noise it memorised. Until it has seen
`warm` updates, ppo.py uses plain GAE. Its state is kept in memory only: a resumed run warms up again.
"""
from __future__ import annotations

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F


def seat_next(game: np.ndarray, mover: np.ndarray, real: np.ndarray, v: np.ndarray) -> np.ndarray:
    """V at the seat's next decision, or the result at its last one."""
    n = len(game)
    key = game.astype(np.int64) * 8 + mover
    order = np.lexsort((np.arange(n), key))
    k = key[order]
    last = np.r_[k[1:] != k[:-1], True]
    nxt = np.empty(n, np.float32)
    nxt[order] = np.where(last, real[order], v[np.r_[order[1:], order[-1]]])
    return nxt


def q_gae(game, mover, real, v, q, lam):
    order = np.lexsort((np.arange(len(game)), mover, game))
    adv = np.zeros(len(game), dtype=np.float32)
    g, m = game[order], mover[order]
    brk = np.flatnonzero((g[1:] != g[:-1]) | (m[1:] != m[:-1])) + 1
    for seq in np.split(order, brk):
        last = 0.0
        for j in range(len(seq) - 1, -1, -1):
            i = seq[j]
            nxt = real[i] if j == len(seq) - 1 else v[seq[j + 1]]
            last = (q[i] - v[i]) + lam * ((nxt - q[i]) + last)
            adv[i] = last
    return adv


class _Net(nn.Module):
    def __init__(self, spec, w):
        super().__init__()
        self.trunk = nn.Sequential(nn.Linear(spec["d_obs"] + spec["d_hidden"], w), nn.ReLU(), nn.Linear(w, w))
        self.emb = nn.Embedding(spec["n_actions"], 32)
        self.a1 = nn.Linear(spec["d_action"] + 32, w)
        self.r = nn.Sequential(nn.ReLU(), nn.Dropout(0.1), nn.Linear(w, w), nn.ReLU(), nn.Linear(w, 1))


class QAdv:
    def __init__(self, spec, dev, width=256, window=10, passes=2, lr=1e-3, warm=2):
        assert spec.get("d_action", 0) > 0, "--qadv needs per-action features"
        self.dev, self.window, self.passes, self.warm, self.seen = dev, window, passes, warm, 0
        self.net = _Net(spec, width).to(dev)
        self.opt = torch.optim.AdamW(self.net.parameters(), lr, weight_decay=1e-2)
        self.osc = torch.tensor(spec["obs_scale"], device=dev)
        self.hsc = torch.tensor(spec["hidden_scale"], device=dev)
        self.asc = torch.tensor(spec["action_scale"], device=dev)
        self.buf: list[dict] = []
        self.stats: dict = {}

    def _taken(self, B, rows):
        """Centred residual of the action taken, for rows (device indices) of batch B."""
        net = self.net
        h = net.trunk(torch.cat([B["obs"][rows].float() * self.osc, B["hid"][rows].float() * self.hsc], 1))
        c = B["cnt"][rows]
        rec = torch.repeat_interleave(torch.arange(len(rows), device=self.dev), c)
        start = torch.cumsum(c, 0) - c
        flat = B["off"][rows][rec] + (torch.arange(len(rec), device=self.dev) - start[rec])
        x = torch.cat([B["afeat"][flat].float() * self.asc, F.dropout(net.emb(B["ids"][flat]), 0.3, net.training)], 1)
        r = net.r(h[rec] + net.a1(x))[:, 0]
        mean = torch.zeros(len(rows), device=self.dev).index_add_(0, rec, B["pi"][flat] * r)
        return (r - mean[rec])[start + B["act"][rows]]

    def batch(self, obs, hid, afeat, ids, cnt, act, pi, delta) -> dict:
        """obs, hid: uint8 tensors per record; afeat, ids, pi: per legal action in record order; cnt: legal actions per
        record; act: the taken action's position; delta: numpy, per record."""
        cnt = cnt.to(self.dev)
        off = torch.cumsum(cnt, 0) - cnt
        return {"obs": obs, "hid": hid, "afeat": afeat, "ids": ids, "cnt": cnt, "off": off, "act": act, "pi": pi,
                "delta": torch.from_numpy(delta.astype(np.float32)).to(self.dev), "multi": torch.nonzero(cnt > 1)[:, 0]}

    def judge(self, B) -> np.ndarray | None:
        """The taken actions' centred residuals for a batch the net has not been trained on; None while warming up."""
        if self.seen < self.warm:
            return None
        self.net.eval()
        n = len(B["cnt"])
        out = torch.zeros(n, device=self.dev)
        with torch.no_grad():
            for i in range(0, n, 16384):
                rows = torch.arange(i, min(i + 16384, n), device=self.dev)
                out[rows] = self._taken(B, rows)
        a = out.cpu().numpy()
        m = B["multi"].cpu().numpy()
        d = B["delta"].cpu().numpy()
        if len(m) > 10:
            self.stats = {"q_corr": float(np.corrcoef(a[m], d[m])[0, 1]), "q_sd": float(a[m].std()), "d_sd": float(d[m].std())}
        return a

    def learn(self, B):
        """Add the batch and train on the window."""
        self.buf.append(B)
        del self.buf[:-self.window]
        self.seen += 1
        self.net.train()
        tot, k = 0.0, 0
        passes = self.passes if self.seen > 1 else 2 * self.passes
        for _ in range(passes):
            plan = [(bi, rows) for bi, b in enumerate(self.buf)
                    for rows in torch.split(b["multi"][torch.randperm(len(b["multi"]), device=self.dev)], 4096)]
            for j in torch.randperm(len(plan)).tolist():
                bi, rows = plan[j]
                loss = F.mse_loss(self._taken(self.buf[bi], rows), self.buf[bi]["delta"][rows])
                self.opt.zero_grad()
                loss.backward()
                self.opt.step()
                tot += loss.item()
                k += 1
        self.stats["q_loss"] = tot / max(k, 1)
