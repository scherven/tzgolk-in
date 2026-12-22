#!/usr/bin/env python3
# Copied verbatim from mtg/tools/critic_fit.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Critics fitted offline on many self-play games, cross-fitted: every game's
value estimates come from a critic that never saw that game.

usage: python3.12 mtg/tools/critic_fit.py --data DIR --net NET --out DIR
              [--kind trunk] [--folds 5] [--seeds 1] [--width 256] [--blocks 2]
              [--drop 0.2] [--iddrop 0.6] [--lr 1e-3] [--epochs 4] [--oracle]
       python3.12 mtg/tools/critic_fit.py --data DIR2 --net NET --out DIR3 --apply DIR

Writes OUT/cNNN.npy, the margin estimate (win = +2, loss = -2) of every
record, ready for ppo_noise.py --critic, OUT/folds.json and OUT/log.jsonl.
Games of the other folds taught a fold's critic their outcomes, so products
of gradients across folds are not independent; ppo_noise.py then only pairs
games within a fold (few folds = more pairs). The nets are kept
(OUT/model-fF-sS.pt); --apply DIR uses them, averaged, on other games.

Kinds (all see the opponent's hand, as ppo.py's critic may):
  dense   the run's own critic design (--critic-dense): dense observation +
          4 numbers about the opponent's hand
  trunk   the policy net's trunk features (frozen), the dense observation and
          the cards in the opponent's hand, each card read through the policy
          net's card encoder (frozen)
  ents    its own net (width x blocks): dense observation, every card the
          mover sees and the opponent's hand, cards read only through the rule
          table, card ids dropped at random in training (--iddrop) so it can't
          recognise single games (the design that held up best in net_study.py)
With --oracle an ents critic also reads the next 12 cards of both libraries
(oracle.lib.u16, mtg/research/bridge2/EXTRAS.md), by how soon they come. They
are fixed before the action, so the critic stays a legal baseline.
Folds are whole chunks. One training chunk decides when to stop. Loss:
log-loss on who won.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import sys
import time
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ppo_noise import REPO, STOP, chunk_dirs, device, load_net, on_signal  # noqa: E402
import torch  # noqa: E402
import torch.nn as nn  # noqa: E402
import torch.nn.functional as F  # noqa: E402
from model import Block  # noqa: E402
from ppo import margin_rel  # noqa: E402
from shards import DevRagged, Ragged, load_iteration  # noqa: E402


class Critic(nn.Module):
    def __init__(self, dims, width, blocks, drop):
        """dims: input widths of the parts (each gets its own linear stem)."""
        super().__init__()
        self.stems = nn.ModuleList([nn.Sequential(nn.LayerNorm(d) if ln else nn.Identity(), nn.Linear(d, width)) for d, ln in dims])
        self.blocks = nn.ModuleList([nn.Sequential(nn.LayerNorm(width), nn.Linear(width, width), nn.ReLU(), nn.Dropout(drop), nn.Linear(width, width))
                                     for _ in range(blocks)])
        self.drop = nn.Dropout(drop)
        self.ln = nn.LayerNorm(width)
        self.out = nn.Linear(width, 1)

    def forward(self, xs):
        h = F.relu(sum(s(x) for s, x in zip(self.stems, xs)))
        h = self.drop(h)
        for b in self.blocks:
            h = h + b(h)
        return self.out(F.relu(self.ln(h)))[:, 0]


class EntCritic(nn.Module):
    def __init__(self, spec, table, width, blocks, iddrop, hdrop, slots, ordrop=0.3, ent_hidden=256, head=128):
        super().__init__()
        e = spec["entity"]
        self.register_buffer("table", table, persistent=False)
        self.slots, self.width, self.iddrop, self.hdrop, self.ctx_row = slots, width, iddrop, hdrop, e["context_row"]
        self.div, self.ordrop = e["sparse_div"], ordrop
        self.stem = nn.Linear(spec["d_obs"] + spec["d_hidden"], width)
        self.ent1 = nn.Linear(table.shape[1], ent_hidden)
        self.ent_out = nn.Linear(ent_hidden, slots * width)
        self.ent_ctx = nn.Linear(ent_hidden, width)
        for m in (self.ent_out, self.ent_ctx):
            nn.init.normal_(m.weight, std=0.01)
            nn.init.zeros_(m.bias)
        self.blocks = nn.ModuleList([Block(width) for _ in range(blocks)])
        self.ln_f = nn.LayerNorm(width)
        self.out1, self.out2 = nn.Linear(width, head), nn.Linear(head, 1)

    def forward(self, xs):
        dense, ids, row = xs
        enc = F.relu(self.ent1(self.table))
        T = self.ent_out(enc).reshape(-1, self.width)
        w = torch.ones(len(ids), device=dense.device)
        if self.training and self.iddrop:
            p = torch.where(ids % self.slots >= self.div, self.ordrop, self.iddrop)
            w = (torch.rand(len(ids), device=dense.device) >= p).float() / (1 - p)
        cnt = torch.zeros(len(dense), T.shape[0], device=dense.device).index_put_((row, ids), w, accumulate=True)
        h = F.relu(self.stem(dense) + cnt @ T + self.ent_ctx(enc[self.ctx_row])[None])
        for b in self.blocks:
            y = F.relu(b.fc1(b.ln(h)))
            h = h + b.fc2(F.dropout(y, self.hdrop, self.training))
        return self.out2(F.relu(self.out1(F.relu(self.ln_f(h)))))[:, 0]


class Data:
    """All chunks' critic inputs on the device (uint8 / float16)."""

    def __init__(self, ds, m, kind, dev, oracle=False):
        self.dev, self.kind = dev, kind
        self.obs, self.hid, self.z, self.y, self.chunk, self.names, self.n = [], [], [], [], [], [], []
        hid_ids, hid_n, pub_ids, pub_n = [], [], [], []
        div = m.ent["sparse_div"]
        self.slots = div + (2 * (1 + max(BANDS)) if oracle else 0)
        for ci, d in enumerate(ds):
            b = load_iteration(d, m.spec)
            n = len(b["act"])
            obs = torch.from_numpy(b["obs"]).to(dev)
            if kind == "ents":
                lists = [(b["sp"], b["nsp"]), (b["hsp"], b["nhsp"])]
                conv = [((x // div) * self.slots + x % div, c) for x, c in lists]
                if oracle:
                    conv.append(load_oracle(d, n, div, self.slots))
                pub_ids.append(merge_ragged(conv)); pub_n.append(sum(c for _, c in conv))
            elif kind == "trunk":
                sp = DevRagged(Ragged(b["sp"], b["nsp"]), dev)
                zs = []
                with torch.no_grad():
                    for i in range(0, n, 8192):
                        rows = np.arange(i, min(i + 8192, n))
                        sl = torch.from_numpy(rows).to(dev)
                        zs.append(m.trunk(obs[sl], sp.take(rows, sl)[:2]).to(torch.float16))
                self.z.append(torch.cat(zs))
            self.obs.append(obs)
            self.hid.append(torch.from_numpy(b["hid"]).to(dev))
            self.y.append(margin_rel(b["score_rel"], b["n"]).astype(np.float32))
            self.names.append(d.name)
            self.n.append(n)
            hid_ids.append(b["hsp"]); hid_n.append(b["nhsp"])
            print(f"loaded {d.name}", flush=True)
        self.off = np.cumsum([0] + self.n)
        self.obs, self.hid = torch.cat(self.obs), torch.cat(self.hid)
        self.z = torch.cat(self.z) if self.z else None
        self.y_np = np.concatenate(self.y)
        self.y = torch.from_numpy(self.y_np).to(dev)
        self.hand = DevRagged(Ragged(np.concatenate(hid_ids).astype(np.int64), np.concatenate(hid_n)), dev)
        self.ids = DevRagged(Ragged(np.concatenate(pub_ids).astype(np.int32), np.concatenate(pub_n)), dev) if kind == "ents" else None
        with torch.no_grad():
            self.enc = m._enc().detach()  # per card: the policy net's encoder output
            self.div = div
        self.m = m
        if dev.type == "mps":
            torch.mps.empty_cache()

    def card_sum(self, r, rows, sl, weight=None):
        ids, row, col, _ = r.take(rows, sl)
        out = torch.zeros(len(rows), self.enc.shape[1], device=self.dev)
        if len(ids):
            e = self.enc[ids // self.div]
            if weight is not None:
                e = e * weight(col)[:, None]
            out.index_add_(0, row, e)
        return out

    def batch(self, rows):
        sl = torch.from_numpy(rows).to(self.dev)
        xs = [self.obs[sl].float() * self.m.obs_scale, self.hid[sl].float() * self.m.hid_scale]
        if self.kind == "ents":
            ids, row, _, _ = self.ids.take(rows, sl)
            return [torch.cat(xs, 1), ids.long(), row], sl
        if self.kind == "trunk":
            xs += [self.z[sl].float(), self.card_sum(self.hand, rows, sl)]
        return xs, sl

    def make(self, a):
        if self.kind == "ents":
            return EntCritic(self.m.spec, self.m.table.detach().clone(), a.width, a.blocks, a.iddrop, a.drop, self.slots, a.ordrop)
        return Critic(self.dims(), a.width, a.blocks, a.drop)

    def dims(self):
        d = [(self.obs.shape[1], False), (self.hid.shape[1], False)]
        if self.kind == "trunk":
            d += [(self.z.shape[1], True), (self.enc.shape[1], True)]
        return d


BANDS = (0, 1, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4)  # library depth -> its own slot


def load_oracle(d, n, div, slots):
    """The next cards of both libraries as ids (card x slots + slot), with the
    records in load_iteration's order (shard by shard)."""
    lib = np.concatenate([np.fromfile(s / "oracle.lib.u16", "<u2") for s in sorted(d.glob("s[0-9][0-9]"))]).reshape(-1, 2, 12).astype(np.int64)
    assert len(lib) == n, (len(lib), n)
    slot = div + np.arange(2)[:, None] * (1 + max(BANDS)) + np.array(BANDS)[None]
    ids = lib * slots + slot[None]
    keep = lib > 0
    return ids[keep], keep.sum((1, 2))


def merge_ragged(parts):
    """Several (flat ids, counts) lists as one list per row, in order."""
    n = len(parts[0][1])
    key = np.concatenate([np.repeat(np.arange(n), c) for _, c in parts])
    return np.concatenate([x for x, _ in parts])[np.argsort(key, kind="stable")]


def ev(y, v):
    return float(1 - np.var(y - v) / np.var(y))


def predict(net, data, rows):
    net.eval()
    out = np.zeros(len(rows), np.float32)
    with torch.no_grad():
        for i in range(0, len(rows), 16384):
            xs, _ = data.batch(rows[i:i + 16384])
            out[i:i + 16384] = (4 * torch.sigmoid(net(xs)) - 2).cpu().numpy()
    return out


def fit(data, tr, va, a, seed, dev):
    torch.manual_seed(seed)
    net = data.make(a).to(dev)
    opt = torch.optim.AdamW(net.parameters(), lr=a.lr, weight_decay=a.wd)
    rng = np.random.default_rng(seed)
    best, state, hist, bad = -9, None, [], 0
    per = max(1, len(tr) // a.batch // a.evals)
    step = 0
    total = a.epochs * (len(tr) // a.batch)
    ema = {k: v.detach().clone() for k, v in net.state_dict().items()}
    for ep in range(a.epochs):
        perm = rng.permutation(tr)
        for i in range(0, len(perm) - a.batch + 1, a.batch):
            net.train()
            for g in opt.param_groups:
                g["lr"] = a.lr * min(1, (step + 1) / 100) * 0.5 * (1 + np.cos(np.pi * step / total))
            xs, sl = data.batch(perm[i:i + a.batch])
            t = (data.y[sl] + 2) / 4
            loss = F.binary_cross_entropy_with_logits(net(xs), t)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            opt.step()
            with torch.no_grad():
                for k, v in net.state_dict().items():
                    ema[k].lerp_(v, 1 - min(0.99, (1 + step) / (10 + step)))
            step += 1
            if step % per == 0:
                cur = {k: v.detach().clone() for k, v in net.state_dict().items()}
                net.load_state_dict(ema)
                e = ev(data.y_np[va], predict(net, data, va))
                hist.append(round(e, 4))
                if e > best:
                    best, state, bad = e, {k: v.clone() for k, v in ema.items()}, 0
                else:
                    bad += 1
                net.load_state_dict(cur)
                if STOP["n"]:
                    sys.exit(1)
                if bad >= 2 * a.evals:
                    break
        if bad >= 2 * a.evals:
            break
    net.load_state_dict(state)
    return net, best, hist


def main():
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--net", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--chunks", default=None)
    ap.add_argument("--kind", choices=("dense", "trunk", "ents"), default="ents")
    ap.add_argument("--folds", type=int, default=5)
    ap.add_argument("--only-fold", dest="only_fold", type=int, default=None)
    ap.add_argument("--seeds", type=int, default=1)
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=2)
    ap.add_argument("--drop", type=float, default=0.2)
    ap.add_argument("--iddrop", type=float, default=0.6)
    ap.add_argument("--wd", type=float, default=1e-2)
    ap.add_argument("--lr", type=float, default=1e-3)
    ap.add_argument("--batch", type=int, default=4096)
    ap.add_argument("--epochs", type=int, default=4)
    ap.add_argument("--evals", type=int, default=4, help="validation checks per epoch")
    ap.add_argument("--oracle", action="store_true")
    ap.add_argument("--ordrop", type=float, default=0.3, help="dropout of the oracle's cards")
    ap.add_argument("--apply", type=Path, default=None)
    a = ap.parse_args()
    dev = device()
    a.out.mkdir(parents=True, exist_ok=True)
    m = load_net(a.net, dev)
    ds = chunk_dirs(a.data, a.chunks)
    if a.apply:
        cfg = json.loads((a.apply / "config.json").read_text())
        for k in ("kind", "width", "blocks", "drop", "iddrop", "oracle", "ordrop"):
            setattr(a, k, cfg[k])
        for d in ds:  # one chunk at a time
            if (a.out / f"{d.name}.npy").exists() or STOP["n"]:
                continue
            data = Data([d], m, a.kind, dev, a.oracle)
            fs = sorted(a.apply.glob("model-*.pt"))
            pred = 0
            for f in fs:
                net = data.make(a).to(dev)
                net.load_state_dict(torch.load(f, map_location=dev))
                pred = pred + predict(net, data, np.arange(data.n[0])) / len(fs)
            np.save(a.out / "tmp.npy", pred)
            os.replace(a.out / "tmp.npy", a.out / f"{d.name}.npy")
            print(f"{d.name}: EV {ev(data.y_np, pred):.4f} ({len(fs)} nets)", flush=True)
        return
    (a.out / "config.json").write_text(json.dumps({k: str(v) if isinstance(v, Path) else v for k, v in vars(a).items()}))
    data = Data(ds, m, a.kind, dev, a.oracle)
    fold = np.array([i * a.folds // len(ds) for i in range(len(ds))])
    (a.out / "folds.json").write_text(json.dumps({n: int(f) for n, f in zip(data.names, fold)}))
    for f in range(a.folds):
        if a.only_fold is not None and f != a.only_fold:
            continue
        test = np.flatnonzero(fold == f)
        if all((a.out / f"{data.names[c]}.npy").exists() for c in test):
            continue
        rest = np.flatnonzero(fold != f)
        val = rest[(f * 7) % len(rest)]  # one chunk to stop on
        rows = lambda cs: np.concatenate([np.arange(data.off[c], data.off[c + 1]) for c in cs])
        tr, va, te = rows([c for c in rest if c != val]), rows([val]), rows(test)
        pred, t0 = 0, time.time()
        for s in range(a.seeds):
            net, best, hist = fit(data, tr, va, a, 100 * f + s, dev)
            torch.save(net.state_dict(), a.out / f"model-f{f}-s{s}.pt")
            if dev.type == "mps":
                torch.mps.empty_cache()
            p = predict(net, data, te)
            pred = pred + p / a.seeds
            print(f"fold {f} seed {s}: val EV {best:.4f} (curve {hist}), held-out EV {ev(data.y_np[te], p):.4f}, {time.time() - t0:.0f}s", flush=True)
        row = {"fold": f, "kind": a.kind, "width": a.width, "blocks": a.blocks, "drop": a.drop, "iddrop": a.iddrop, "oracle": a.oracle, "ordrop": a.ordrop, "wd": a.wd, "lr": a.lr, "seeds": a.seeds,
               "train_games": 1000 * (len(rest) - 1), "val_ev": best, "ev": ev(data.y_np[te], pred), "secs": round(time.time() - t0)}
        with open(a.out / "log.jsonl", "a") as lf:
            lf.write(json.dumps(row) + "\n")
        print(row, flush=True)
        i = 0
        for c in test:
            k = data.n[c]
            np.save(a.out / "tmp.npy", pred[i:i + k])
            os.replace(a.out / "tmp.npy", a.out / f"{data.names[c]}.npy")
            i += k
        if STOP["n"]:
            break


if __name__ == "__main__":
    main()
