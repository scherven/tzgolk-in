#!/usr/bin/env python3
# Copied verbatim from mtg/tools/ppo_steps.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""What one PPO iteration does to the net, repeated on independent games.

usage: python3.12 mtg/tools/ppo_steps.py update --data DIR --net NET --out DIR
              [--chunks 0-19] [--per 1] [--lr 3e-4] [--lr-final X] [--epochs 3]
              [--minibatch 4096] [--gae 0.8] [--ent 0.01] [--critic NPY-DIR]
       python3.12 mtg/tools/ppo_steps.py big --data DIR --net NET --to OUT.safetensors
              [--chunks 0-15] [--minibatch 65536] [--lr 3e-4 --lr-final 0] [--epochs 2] [--gae 0.8] [--critic NPY-DIR]
       python3.12 mtg/tools/ppo_steps.py function --out DIR --data DIR --net NET --ref 19
       python3.12 mtg/tools/ppo_steps.py stats --out DIR
       python3.12 mtg/tools/ppo_steps.py gain --out DIR --grads DIR   (DIR of ppo_noise.py grads)
       python3.12 mtg/tools/ppo_steps.py heldout --out DIR --data DIR --net NET [--critic NPY-DIR]
       python3.12 mtg/tools/ppo_steps.py scan --out DIR --data DIR --net NET [--scales 1,3,6,12,24] [--critic NPY-DIR]
       python3.12 mtg/tools/ppo_steps.py surrogate --data DIR --net NET --nets A.safetensors ...
              --to OUT.jsonl [--chunks 0-19] [--critic NPY-DIR]
       python3.12 mtg/tools/ppo_steps.py mix --net NET --to OUT.safetensors
              [--mean DIR --scale 1] [--noise DIR --nscale 1 --seed 1]
              [--add DIR/u000.npy=0.05 ...]

update: ppo.py's update (selfplay/train/ppo.py, same losses, GAE, clipping,
value heads and Adam state from the run's state.pt, momentum reset) from the
SAME starting net on each chunk of games, one file of weight changes per chunk
(--per N: N chunks together, one bigger batch). big: one PPO update on many
chunks at once with large minibatches (policy only, gradients accumulated
over parts of 4,096 decisions), written as a net for the arena. Changes from different chunks
share only their signal, so their cross products separate signal from noise,
as in ppo_noise.py. function: the same changes as changes of the policy on
held-out decisions (KL units). gain: first-order win rate each change would
add, sum over the seat's decisions of advantage x change of log pi, measured
on the games of the other chunks (lambda 1 is the unbiased one). heldout: what
each update gains on its own games against what it gains on other games (the
surrogate below). scan: the average of the updates, followed 1, 3, ... times
as far, judged on games those updates did not see. surrogate:
the same for whole nets. All three use probability ratios (sum over a seat's
decisions of (ratio - 1) x advantage) and give KL, entropy, the share of top
moves changed, the gain between the two players that take their top move, and
the gain of simply being less random at the same KL. mix (--mean: scale x the mean
change, i.e. the signal with the noise averaged down; --noise: nscale x the
noise of one update, half the changes added and half subtracted, so the signal
cancels): net + a combination of changes, for an
arena.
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
from ppo_noise import (REPO, RUN, STOP, Chunk, chunk_dirs, critic_values, device, load_net, load_state, on_signal,  # noqa: E402
                       policy_params, ustat)
import torch  # noqa: E402
from ppo import gae, value_losses, value_pool  # noqa: E402
from shards import Ragged  # noqa: E402


def make_opt(m, st, lr, eps=1e-8):
    """Adam with the run's second moments and step count, momentum zero."""
    opt = torch.optim.Adam(m.parameters(), lr=lr)
    sd = {"state": {k: {**v, "exp_avg": torch.zeros_like(v["exp_avg"])} for k, v in st["opt"]["state"].items()},
          "param_groups": [{**st["opt"]["param_groups"][0], "lr": lr, "eps": eps}]}
    opt.load_state_dict(sd)
    return opt


PARTS = {"cards": ("sparse.", "policy."), "table": ("ent1.", "ent_out."), "stem": ("stem.", "ent_ctx."),
         "blocks": ("blocks.", "ln_f."), "head": ("act_q.", "act1.", "act2.", "ent_act.")}


def slow_params(m, spec):
    """--slow cards,table=0.1: these parts of the net move at 0.1 x the rate."""
    if not spec:
        return [], 1.0
    names, mult = spec.split("=")
    pre = tuple(x for n in names.split(",") for x in PARTS[n])
    return [p for n, p in policy_params(m) if n.startswith(pre)], float(mult)


def step_slow(opt, slow, mult):
    old = [p.detach().clone() for p in slow]
    opt.step()
    with torch.no_grad():
        for p, o in zip(slow, old):
            p.copy_(o + mult * (p - o))


def ppo_update(m, opt, chs, advs, a, rng, dev, on_step=None):
    """The training loop of ppo.py (value heads on their own sample) over the
    decisions of several chunks. Minibatches mix chunks in proportion."""
    P = m.spec["max_players"]
    n = sum(c.n for c in chs)
    advn = np.concatenate(advs)
    advn = (advn - advn.mean()) / (advn.std() + 1e-8)
    off = np.cumsum([0] + [c.n for c in chs])
    t_adv = [torch.from_numpy(advn[off[i]:off[i + 1]].astype(np.float32)).to(dev) for i in range(len(chs))]
    m.eval()
    old_lp = [torch.from_numpy(c.logp(m)[0]).to(dev) for c in chs]
    vps = []
    for c in chs:
        b = c.b
        present = np.arange(P)[None, :] < b["n"][:, None]
        vps.append(value_pool(b, c.n, m.spec["score_scale"], present, False, 0, Ragged(b["sp"], b["nsp"]), Ragged(b["hsp"], b["nhsp"]),
                              [], 0.1, a.epochs * c.n, rng, dev) if a.value else None)
    m.train()
    steps = a.epochs * -(-n // a.minibatch)
    dstats, k = torch.zeros(7, device=dev), 0
    slow, mult = slow_params(m, a.slow)
    vstep = [0] * len(chs)
    for ep in range(a.epochs):
        perms = [rng.permutation(c.n) for c in chs]
        nmb = -(-n // a.minibatch)
        for i in range(nmb):
            if a.lr_final is not None:
                for g in opt.param_groups:
                    g["lr"] = a.lr + (a.lr_final - a.lr) * k / steps
            opt.zero_grad(set_to_none=True)
            for ci, c in enumerate(chs):
                lo, hi = i * c.n // nmb, (i + 1) * c.n // nmb
                rows = perms[ci][lo:hi]
                share = len(rows) / (n / nmb)
                lp, mask, sl = c.fwd(m, rows)
                new = lp.gather(1, c.act[sl][:, None])[:, 0]
                ratio = torch.exp(new - old_lp[ci][sl])
                ent = -(lp.exp() * lp.masked_fill(~mask, 0)).sum(1).mean()
                A = t_adv[ci][sl]
                pl = -torch.min(ratio * A, ratio.clamp(1 - a.clip, 1 + a.clip) * A).mean()
                loss = pl - a.ent * ent
                if a.value:
                    vl, pvl = value_losses(m, vps[ci], vstep[ci], len(rows), P, False)
                    vstep[ci] += 1
                    loss = loss + vl + 0.5 * pvl
                (loss * share).backward()
                with torch.no_grad():
                    z = torch.zeros((), device=dev)
                    dstats += share * torch.stack([pl.detach(), ent.detach(), vl.detach() if a.value else z, pvl.detach() if a.value else z,
                                                   (old_lp[ci][sl] - new).mean(), ((ratio - 1).abs() > a.clip).float().mean(), z])
            gn = torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0)
            dstats[6] += gn
            step_slow(opt, slow, mult)
            k += 1
            if on_step:
                on_step(k, steps)
    m.eval()
    return dict(zip(("pl", "ent", "vl", "pvl", "kl", "clip", "gnorm"), [round(x / k, 5) for x in dstats.tolist()])), k


def slim(c):
    """Keep only what the policy update needs of a chunk, in small types."""
    for r in (c.sp, c.legal):
        r.flat = r.flat.to(torch.int32)
        take = r.take
        r.take = lambda rows, sl, take=take: (lambda t: (t[0].long(), *t[1:]))(take(rows, sl))
    c.b = {k: c.b[k] for k in ("kind",)}
    c.real = c.hid = None
    return c


def cmd_big(a, dev):
    """One large-batch PPO update of the policy; see the module docstring."""
    SUB = 4096
    if a.to.exists():
        print(a.to, "exists")
        return
    st = load_state()
    m = load_net(a.net, dev, st)
    ds = chunk_dirs(a.data, a.chunks)
    chs, advs, old = [], [], []
    for d in ds:
        c = Chunk(d, m.spec, dev)
        advs.append(gae(c.b["game"], c.b["mover"], c.real, critic_values(a, c, d, m), a.gae)[0])
        old.append(torch.from_numpy(c.logp(m)[0]).to(dev))
        chs.append(slim(c))
        print(f"loaded {d.name}", flush=True)
    al = np.concatenate(advs)
    mu, sd = al.mean(), al.std() + 1e-8
    advs = [torch.from_numpy(((x - mu) / sd).astype(np.float32)).to(dev) for x in advs]
    for p in m.parameters():
        p.requires_grad_(True)
    w0 = flat(m).clone()
    opt = make_opt(m, st, a.lr, a.eps)
    rng = np.random.default_rng(a.seed)
    acc = max(1, a.minibatch // SUB)
    nsub = sum(c.n // SUB for c in chs)
    steps = a.epochs * (nsub // acc)
    k, t0, log = 0, time.time(), []
    params = [p for _, p in policy_params(m)]
    slow, mult = slow_params(m, a.slow)
    m.train()
    for ep in range(a.epochs):
        parts = []
        for ci, c in enumerate(chs):
            perm = rng.permutation(c.n)
            parts += [(ci, perm[i:i + SUB]) for i in range(0, c.n - SUB + 1, SUB)]
        order = rng.permutation(len(parts))
        tot = torch.zeros(5, device=dev)
        for s in range(nsub // acc):
            for g in opt.param_groups:
                g["lr"] = a.lr if a.lr_final is None else a.lr + (a.lr_final - a.lr) * k / steps
            opt.zero_grad(set_to_none=True)
            for j in order[s * acc:(s + 1) * acc]:
                ci, rows = parts[j]
                c = chs[ci]
                lp, mask, sl = c.fwd(m, rows)
                new = lp.gather(1, c.act[sl][:, None])[:, 0]
                ratio = torch.exp(new - old[ci][sl])
                ent = -(lp.exp() * lp.masked_fill(~mask, 0)).sum(1).mean()
                A = advs[ci][sl]
                pl = -torch.min(ratio * A, ratio.clamp(1 - a.clip, 1 + a.clip) * A).mean()
                ((pl - a.ent * ent) / acc).backward()
                with torch.no_grad():
                    tot[:4] += torch.stack([pl.detach(), ent.detach(), (old[ci][sl] - new).mean(), ((ratio - 1).abs() > a.clip).float().mean()]) / acc
            tot[4] += torch.nn.utils.clip_grad_norm_(params, 1.0)
            step_slow(opt, slow, mult)
            k += 1
        row = dict(zip(("pl", "ent", "kl", "clip", "gnorm"), [round(x / (nsub // acc), 5) for x in tot.tolist()]))
        log.append(row)
        print(f"epoch {ep + 1}: {row} {k}/{steps} steps {time.time() - t0:.0f}s", flush=True)
        if STOP["n"]:
            sys.exit(1)
    m.eval()
    du = (flat(m) - w0).cpu().numpy()
    a.to.parent.mkdir(parents=True, exist_ok=True)
    f = a.to.with_suffix(".du.npy")
    np.save(f, du.astype(np.float16))
    cfg = {x: getattr(a, x) for x in ("lr", "lr_final", "epochs", "minibatch", "gae", "ent", "clip", "net", "critic", "chunks", "seed", "eps", "slow")}
    a.to.with_suffix(".json").write_text(json.dumps({**cfg, "data": str(a.data), "steps": steps, "norm": float(np.linalg.norm(du)), "log": log}, indent=1))
    a.mean = a.noise = None
    a.add = [f"{f}=1"]
    cmd_mix(a, dev)


def flat(m):
    return torch.cat([p.detach().reshape(-1) for _, p in policy_params(m)])


def cmd_update(a, dev):
    a.out.mkdir(parents=True, exist_ok=True)
    st = load_state()
    cfg = {k: getattr(a, k) for k in ("lr", "lr_final", "epochs", "minibatch", "gae", "ent", "clip", "per", "net", "critic", "value", "eps", "slow", "shuffle")}
    (a.out / "config.json").write_text(json.dumps({**cfg, "data": str(a.data)}))
    ds = chunk_dirs(a.data, a.chunks)
    for g in range(len(ds) // a.per):
        part = ds[g * a.per:(g + 1) * a.per]
        f = a.out / f"u{int(part[0].name[1:]):03d}.npy"
        if f.exists():
            continue
        if STOP["n"]:
            break
        t0 = time.time()
        m = load_net(a.net, dev, st)
        for p in m.parameters():
            p.requires_grad_(True)
        w0 = flat(m).clone()
        opt = make_opt(m, st, a.lr, a.eps)
        chs = [Chunk(d, m.spec, dev) for d in part]
        advs = [gae(c.b["game"], c.b["mover"], c.real, critic_values(a, c, d, m), a.gae)[0] for c, d in zip(chs, part)]
        if a.shuffle:  # advantages dealt out at random: pure noise of the same size
            advs = [np.random.default_rng(77 + g).permutation(x) for x in advs]
        stats, k = ppo_update(m, opt, chs, advs, a, np.random.default_rng(1000 + g), dev)
        du = (flat(m) - w0).cpu().numpy()
        np.save(a.out / "tmp.npy", du.astype(np.float16))
        os.replace(a.out / "tmp.npy", f)
        with open(a.out / "log.jsonl", "a") as lf:
            lf.write(json.dumps({"u": f.name, "steps": k, "norm": float(np.linalg.norm(du)), **stats, "secs": round(time.time() - t0, 1)}) + "\n")
        print(f.name, stats, f"|du| {np.linalg.norm(du):.3f} {k} steps {time.time() - t0:.0f}s", flush=True)
        del m, opt, chs
        if dev.type == "mps":
            torch.mps.empty_cache()


def set_flat(m, w):
    i = 0
    with torch.no_grad():
        for _, p in policy_params(m):
            p.copy_(w[i:i + p.numel()].view_as(p))
            i += p.numel()


def cmd_function(a, dev):
    """OUT/f.npy: per change, sqrt(pi0) x (change of log pi) on 16k held-out
    decisions, scaled so its squared length is E[sum_a pi0 dlogp^2] ~ 2 KL.
    --parts: also with only one part of the net changed (OUT/f-PART.npy):
    free per-card weights, the card-table encoder, stem, blocks, action head."""
    m = load_net(a.net, dev)
    w0 = flat(m).clone()
    ch = Chunk(chunk_dirs(a.data, a.ref)[0], m.spec, dev)
    rows = np.sort(np.random.default_rng(5).choice(ch.n, 16384, replace=False))

    def lps():
        out = []
        with torch.no_grad():
            for i in range(0, len(rows), 4096):
                lp, mask, _ = ch.fwd(m, rows[i:i + 4096])
                out.append(lp[mask])
        return torch.cat(out)
    l0 = lps()
    s = (l0.exp() / len(rows)).sqrt()
    fs = [f for f in sorted(a.out.glob("u*.npy")) if f.stem[1:] != f"{int(a.ref):03d}"]
    masks = {"f": None}
    if a.parts:
        for part, pre in PARTS.items():
            masks[f"f-{part}"] = torch.cat([torch.full((p.numel(),), float(n.startswith(pre)), device=dev) for n, p in policy_params(m)])
        assert int(sum(masks[k] for k in masks if masks[k] is not None).min()) == 1
    for name, mask in masks.items():
        F, kl = [], []
        for f in fs:
            du = torch.from_numpy(np.load(f).astype(np.float32)).to(dev)
            set_flat(m, w0 + (du if mask is None else du * mask))
            d = lps() - l0
            F.append((s * d).cpu().numpy())
            kl.append(float(-(l0.exp() * d).sum() / len(rows)))
        np.save(a.out / f"{name}.npy", np.stack(F))
        print(f"{name}: mean KL(pi0||pi) per update {np.mean(kl):.5f}", flush=True)


def cmd_stats(a, dev):
    def line(name, Y, games):
        u, sd, diag, _ = ustat(Y)
        print(f"{name:16s} total {diag:.4e}  signal {u:.4e} +- {1.96 * sd:.1e} (95%)  share {100 * u / diag:.2f}% ({100 * (u - 1.96 * sd) / diag:.2f}..{100 * (u + 1.96 * sd) / diag:.2f})  "
              f"batch where signal = noise: {games * (diag - u) / u if u > 0 else float('inf'):.0f} games")
    us = sorted(a.out.glob("u*.npy"))
    Y = np.stack([np.load(f).astype(np.float32) for f in us])
    cfg = json.loads((a.out / "config.json").read_text())
    games = 1000 * cfg["per"]
    print(a.out.name, cfg, len(us), "updates")
    line("weights", Y, games)
    for f in sorted(a.out.glob("f*.npy")):
        line("policy (2KL)" if f.stem == "f" else f"  {f.stem[2:]} only", np.load(f).astype(np.float64), games)


def cmd_gain(a, dev):
    from ppo_noise import Sketch
    meta = json.loads((a.grads / "meta.json").read_text())
    norm = json.loads((a.grads / "norm.json").read_text())
    sk = Sketch(meta["layout"], torch.device("cpu"))
    us = sorted(a.out.glob("u*.npy"))
    U = np.stack([sk(torch.from_numpy(np.load(f).astype(np.float32))).numpy() for f in us]).astype(np.float64)
    uc = np.array([int(f.stem[1:]) for f in us])
    per = json.loads((a.out / "config.json").read_text())["per"]
    gs = sorted(a.grads.glob("c[0-9][0-9][0-9].npz"))
    R = [np.load(f)["raw"].astype(np.float64) for f in gs]
    gc = np.concatenate([[int(f.stem[1:])] * len(r) for f, r in zip(gs, R)])
    R = np.concatenate(R)
    print(a.out.name, len(us), "updates; first-order win-rate change per update, in points (measured on other games)")
    for vi, name in enumerate(meta["variants"]):
        if name in ("ent", "null"):
            continue
        # win rate = 1/2 + margin/4; margin gradient per seat-game = decisions per seat-game x the mean-per-decision gradient
        f = 100 / 4 * norm["dec_per_game"] / 2 * norm[name][1]
        ok = (gc[:, None] < uc[None]) | (gc[:, None] >= uc[None] + per)
        ga, ua = np.arange(len(R)), np.arange(len(us))
        se = lambda j: np.sqrt((len(j) - 1) / len(j) * ((j - j.mean()) ** 2).sum())

        def judged(cols):
            M = f * R[:, vi][:, cols] @ U[:, cols].T  # groups x updates
            est = lambda go, uo: (M * ok)[np.ix_(go, uo)].sum() / ok[np.ix_(go, uo)].sum()
            jg = np.array([est(ga[gc != c], ua) for c in np.unique(gc)])
            ju = np.array([est(ga, ua[ua != k]) for k in ua]) if len(ua) > 1 else np.array([est(ga, ua)])
            return est(ga, ua), float(np.hypot(se(jg), se(ju)))
        x, sd = judged(np.arange(R.shape[2]))
        print(f"  judged by {name:8s} {x:+.4f} +- {1.96 * sd:.4f} (95%)")
        if name not in ("gae0.8", "gae0.95", "gae1.0"):
            continue
        for part, pre in PARTS.items():  # which part of the net the gain comes from, against the noise it adds
            cols = np.concatenate([np.arange(*r) for b, r in meta["ranges"].items() if (b + ".").startswith(pre) or (part == "head" and b == "action")])
            x, sd = judged(cols)
            fp = a.out / f"f-{part}.npy"
            noise = ""
            if fp.exists():
                u, _, diag, _ = ustat(np.load(fp).astype(np.float64))
                kn = (diag - u) / 2
                noise = f"  noise KL {kn:.5f}  gain per noise KL {x / kn:+.0f}  gain^2 per noise KL {np.sign(x) * x * x / kn:+.2f}"
            print(f"      {part:7s} {x:+.4f} +- {1.96 * sd:.4f}{noise}")


def seat_gain(ch, lp, l0, A):
    """Per game: mean over its seats of sum_t (pi/pi0 - 1) A, in points of win rate."""
    r = np.exp(np.clip(lp - l0, -20, 20)) - 1
    return np.bincount(ch.b["game"] * 2 + ch.b["mover"], r * A, minlength=2 * ch.b["n_games"]).reshape(-1, 2).mean(1) * 100 / 4


def cmd_heldout(a, dev):
    """OUT/heldout[-CRITIC].jsonl, a line per (update, chunk); own = the
    update's own games."""
    m = load_net(a.net, dev)
    w0 = flat(m).clone()
    lams = (0.8, 0.95, 1.0)
    us = {int(f.stem[1:]): f for f in sorted(a.out.glob("u*.npy"))}
    ds = {int(d.name[1:]): d for d in chunk_dirs(a.data, a.chunks)}
    # Held-out games come from the same block of 10 chunks as the update's own:
    # a fitted critic's folds (critic_fit.py --folds 2 on 20 chunks), so the
    # update never knew a critic taught by the games that judge it.
    prev = lambda c, k: c // 10 * 10 + (c % 10 - k) % 10
    f = a.out / ("heldout.jsonl" if not a.critic else f"heldout-{Path(a.critic).name}.jsonl")
    done = {(r["u"], r["c"]) for r in map(json.loads, open(f))} if f.exists() else set()
    for c, d in ds.items():
        todo = [(u, c == u) for u in {c, prev(c, 1), prev(c, 3)} if u in us and (u, c) not in done]
        if not todo or STOP["n"]:
            continue
        ch = Chunk(d, m.spec, dev)
        set_flat(m, w0)
        v = critic_values(a, ch, d, m)
        P = Policies(ch, m)
        A = {l: gae(ch.b["game"], ch.b["mover"], ch.real, v, l)[0] for l in lams}
        A = {l: x - x.mean() for l, x in A.items()}
        for u, own in todo:
            set_flat(m, w0 + torch.from_numpy(np.load(us[u]).astype(np.float32)).to(dev))
            l1 = P.lps(m)
            row = {"u": u, "c": c, "own": own, **P.compare(l1, A)}
            for l in (0.8, 1.0):  # the same by decision kind: priority, attack, block, mulligan, target
                row[f"kinds{l}"] = [float(seat_gain(ch, l1[P.at], P.l0[P.at], np.where(ch.b["kind"] == q, A[l], 0)).mean()) for q in range(5)]
            with open(f, "a") as fh:
                fh.write(json.dumps(row) + "\n")
        print(d.name, flush=True)
    rows = [json.loads(x) for x in open(f)]
    print(f"{a.out.name}: win-rate points one update gains, first order in the policy (critic: {a.critic or 'the run'})")
    for own in (True, False):
        r = [x for x in rows if x["own"] == own]
        cs = np.array([x["c"] for x in r])
        out = []
        for l in lams if r else ():
            g = np.array([x[f"g{l}"] for x in r])
            j = np.array([g[cs != c].mean() for c in np.unique(cs)])
            out.append(f"lambda {l}: {g.mean():+.2f} +- {1.96 * np.sqrt((len(j) - 1) / len(j) * ((j - j.mean()) ** 2).sum()):.2f}")
        if not r:
            continue
        t = lambda k: "%+.2f+-%.2f" % (np.mean([x[k] for x in r]), 1.96 * np.std([x[k] for x in r]) / np.sqrt(len(r)))
        if "ent0" in r[0]:
            print(f"    entropy {np.mean([x['ent'] - x['ent0'] for x in r]):+.4f}  top move changed {100 * np.mean([x['top_changed'] for x in r]):.2f}%  between the two top-move players: " + "  ".join(f"lambda {l} {t(f'arg{l}')}" for l in lams))
        for l in (0.8, 1.0):
            K = np.array([x[f"kinds{l}"] for x in r])
            print(f"    by kind, lambda {l}: " + "  ".join(f"{q} {K[:, i].mean():+.2f}+-{1.96 * K[:, i].std() / np.sqrt(len(K)):.2f}" for i, q in enumerate(("priority", "attack", "block", "mulligan", "target"))))
        print(f"  on {'its own' if own else 'other'} games ({len(r)} pairs): " + "  ".join(out) + f"  KL {np.mean([x['kl'] for x in r]):.4f}")


def cmd_surrogate(a, dev):
    """Whole nets against NET on NET's games (--to OUT.jsonl keeps a line per
    net and chunk, so it can stop and go on)."""
    m = load_net(a.net, dev)
    w0 = flat(m).clone()
    from safetensors.torch import load_file
    ws = {}
    for f in a.nets:
        m.load_state_dict(load_file(f), strict=False)
        ws[Path(f).stem] = flat(m).clone()
    lams = (0.8, 0.95, 1.0)
    done = {(r["s"], r["c"]) for r in map(json.loads, open(a.to))} if a.to.exists() else set()
    for d in chunk_dirs(a.data, a.chunks):
        c = int(d.name[1:])
        todo = [k for k in ws if (k, c) not in done]
        if not todo or STOP["n"]:
            continue
        ch = Chunk(d, m.spec, dev)
        set_flat(m, w0)
        v = critic_values(a, ch, d, m)
        P = Policies(ch, m)
        A = {l: gae(ch.b["game"], ch.b["mover"], ch.real, v, l)[0] for l in lams}
        A = {l: x - x.mean() for l, x in A.items()}
        for k in todo:
            set_flat(m, ws[k])
            with open(a.to, "a") as fh:
                fh.write(json.dumps({"s": k, "c": c, "used": 0, **P.compare(P.lps(m), A)}) + "\n")
        print(d.name, flush=True)
    show_scan("whole nets against " + Path(a.net).stem, [json.loads(x) for x in open(a.to)], lams)


class Policies:
    """A chunk's decisions as flat log-probabilities over the legal actions."""

    def __init__(self, ch, m):
        self.ch, self.n = ch, ch.n
        k = ch.b["nlegal"].astype(np.int64)
        self.off = np.r_[0, np.cumsum(k)]
        self.row = np.repeat(np.arange(ch.n), k)
        self.at = self.off[:-1] + ch.b["act"].astype(np.int64)  # the action played (act = its place in the legal list)
        self.l0 = self.lps(m)
        self.p0 = np.exp(self.l0)
        self.top0 = self.top(self.l0)
        s = self.l0 - self.mean(self.l0)[self.row]  # "be less random": the direction of a lower temperature
        self.s, self.ss = s, (self.p0 * s * s).sum() / self.n

    def mean(self, x):
        return np.add.reduceat(self.p0 * x, self.off[:-1])

    def lps(self, m):
        out = []
        with torch.no_grad():
            for i in range(0, self.n, 8192):
                lp, mask, _ = self.ch.fwd(m, np.arange(i, min(i + 8192, self.n)))
                out.append(lp[mask].cpu())
        return torch.cat(out).numpy().astype(np.float64)

    def top(self, l):
        is_top = l == np.maximum.reduceat(l, self.off[:-1])[self.row]
        i = np.flatnonzero(is_top)
        return i[np.r_[True, np.diff(self.row[i]) > 0]]

    def kl(self, l):
        return (self.p0 * (self.l0 - l)).sum() / self.n

    def cooler(self, kl):
        """The same policy at the temperature below 1 whose KL is `kl`."""
        lo, hi = 1.0, 8.0
        for _ in range(18):
            b = (lo + hi) / 2
            l = b * self.l0
            l -= np.log(np.add.reduceat(np.exp(l), self.off[:-1]))[self.row]
            lo, hi = (b, hi) if self.kl(l) < kl else (lo, b)
        return b, l

    def compare(self, l, A):
        """What policy l gains over the one that played (points of win rate,
        first order: the states stay the same), as a random player (g), as the
        same player made less random to the same KL (cool), and between the two
        players that always take their top action (arg)."""
        ch, at = self.ch, self.at
        gain = lambda w, x: float(np.bincount(ch.b["game"] * 2 + ch.b["mover"], w * x, minlength=2 * ch.b["n_games"]).reshape(-1, 2).mean(1).mean() * 25)
        d = l - self.l0
        d = d - self.mean(d)[self.row]
        dd = (self.p0 * d * d).sum() / self.n
        t1 = self.top(l)
        k = self.kl(l)
        beta, lc = self.cooler(k)
        out = {"kl": k, "ent0": float(-(self.p0 * self.l0).sum() / self.n), "ent": float(-(np.exp(l) * l).sum() / self.n), "top_changed": float((t1 != self.top0).mean()),
               "cool_share": float((self.p0 * d * self.s).sum() / self.n * abs((self.p0 * d * self.s).sum() / self.n) / (self.ss * dd)), "beta": beta}
        w_arg = ((at == t1).astype(float) - (at == self.top0)) / self.p0[at]
        for lam, x in A.items():
            out[f"g{lam}"] = gain(np.exp(np.clip(l[at] - self.l0[at], -20, 20)) - 1, x)
            out[f"cool{lam}"] = gain(np.exp(lc[at] - self.l0[at]) - 1, x)
            out[f"arg{lam}"] = gain(w_arg, x)
        return out


def cmd_scan(a, dev):
    """OUT/scan.jsonl: NET + scale x the mean of the updates that did not see
    these games (held out in groups of --hold chunks; with a fitted critic only
    updates from the same block of 10, see heldout), and what it gains on them."""
    m = load_net(a.net, dev)
    w0 = flat(m).clone()
    lams = (0.8, 0.95, 1.0)
    scales = [float(x) for x in a.scales.split(",")]
    us = {int(f.stem[1:]): f for f in sorted(a.out.glob("u*.npy"))}
    f = a.out / ("scan.jsonl" if not a.critic else f"scan-{Path(a.critic).name}.jsonl")
    done = {(r["s"], r["c"]) for r in map(json.loads, open(f))} if f.exists() else set()
    group, mean = None, None
    for d in chunk_dirs(a.data, a.chunks):
        c = int(d.name[1:])
        todo = [s for s in scales if (s, c) not in done]
        if not todo or STOP["n"]:
            continue
        ch = Chunk(d, m.spec, dev)
        set_flat(m, w0)
        v = critic_values(a, ch, d, m)
        P = Policies(ch, m)
        A = {l: gae(ch.b["game"], ch.b["mover"], ch.real, v, l)[0] for l in lams}
        A = {l: x - x.mean() for l, x in A.items()}
        if group != c // a.hold:
            use = [u for u in us if u // a.hold != c // a.hold and (not a.critic or u // 10 == c // 10)]
            mean = sum(np.load(us[u]).astype(np.float32) for u in use) / len(use)
            mean, group = torch.from_numpy(mean).to(dev), c // a.hold
        for s in todo:
            set_flat(m, w0 + s * mean)
            row = {"s": s, "c": c, "used": len(use), **P.compare(P.lps(m), A)}
            with open(f, "a") as fh:
                fh.write(json.dumps(row) + "\n")
        print(d.name, flush=True)
    show_scan(a.out.name, [json.loads(x) for x in open(f)], lams)


def show_scan(name, rows, lams):
    print(f"{name}: {str(rows[0]['used']) + ' updates averaged, ' if rows[0]['used'] else ''}judged on games they did not see; points of win rate, first order in the policy, 95%")
    print("  scale  KL      entropy  top move changed  share that is only 'less random' | gain of the sampled player; of c08 merely made less random, same KL; between the two top-move players")
    for s in sorted({r["s"] for r in rows}):
        r = [x for x in rows if x["s"] == s]
        av = lambda k: np.mean([x[k] for x in r])
        t = lambda k: "%+.2f+-%.2f" % (av(k), 1.96 * np.std([x[k] for x in r], ddof=min(1, len(r) - 1)) / np.sqrt(len(r)))
        print(f"  {s if isinstance(s, str) else 'x%g' % s:<6s} {av('kl'):.4f}  {av('ent') - av('ent0'):+.4f}  {100 * av('top_changed'):5.2f}%  {av('cool_share'):+.2f} | " + " | ".join(f"lambda {l}: {t(f'g{l}')}; {t(f'cool{l}')}; {t(f'arg{l}')}" for l in lams))


def cmd_mix(a, dev):
    from safetensors import safe_open
    from safetensors.numpy import save_file
    with safe_open(a.net, "np") as f:
        meta, sd = f.metadata(), {k: f.get_tensor(k) for k in f.keys()}
    m = load_net(a.net, torch.device("cpu"))
    parts = []
    if a.mean:
        fs = sorted(Path(a.mean).glob("u*.npy"))
        if a.chunks:
            lo, _, hi = a.chunks.partition("-")
            fs = [f for f in fs if int(lo) <= int(f.stem[1:]) <= int(hi or lo)]
        parts = [(f, a.scale / len(fs)) for f in fs]
    if a.noise:
        fs = sorted(Path(a.noise).glob("u*.npy"))
        fs = fs[:len(fs) // 2 * 2]
        sg = np.random.default_rng(a.seed).permutation(np.repeat([1, -1], len(fs) // 2))
        parts += [(f, a.nscale * e / np.sqrt(len(fs))) for f, e in zip(fs, sg)]
    for x in a.add:
        f, w = x.rsplit("=", 1)
        parts.append((Path(f), float(w)))
    tot = 0
    for f, w in parts:
        tot = tot + np.load(f).astype(np.float64) * w
    i = 0
    for n, p in policy_params(m):
        k = p.numel()
        sd[n] = (sd[n].astype(np.float64) + tot[i:i + k].reshape(sd[n].shape)).astype(np.float32)
        i += k
    meta["note"] = f"{Path(a.net).stem} + {len(parts)} changes (mean {a.mean or '-'} x{a.scale}, noise {a.noise or '-'} x{a.nscale})"
    a.to.parent.mkdir(parents=True, exist_ok=True)
    tmp = a.to.with_name(a.to.name + ".tmp")
    save_file(sd, str(tmp), metadata=meta)
    os.replace(tmp, a.to)
    print(a.to, "distance", float(np.linalg.norm(tot)))


def main():
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=("update", "big", "function", "stats", "gain", "heldout", "scan", "surrogate", "mix"))
    ap.add_argument("--data", type=Path)
    ap.add_argument("--net")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--chunks", default=None)
    ap.add_argument("--per", type=int, default=1, help="chunks per update")
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--lr-final", dest="lr_final", type=float, default=None, help="linear decay over the update's steps")
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--minibatch", type=int, default=4096)
    ap.add_argument("--gae", type=float, default=0.8)
    ap.add_argument("--ent", type=float, default=0.01)
    ap.add_argument("--clip", type=float, default=0.2)
    ap.add_argument("--slow", default=None, help="parts of the net that move slower, e.g. cards,table=0.1 (0 = frozen)")
    ap.add_argument("--eps", type=float, default=1e-8, help="Adam's epsilon (ppo.py: torch's default 1e-8)")
    ap.add_argument("--critic", default=None)
    ap.add_argument("--no-value", dest="value", action="store_false", help="leave out the value losses (they only matter through the gradient clip)")
    ap.add_argument("--grads", type=Path)
    ap.add_argument("--nets", nargs="*", default=[])
    ap.add_argument("--ref", default="19")
    ap.add_argument("--parts", action="store_true")
    ap.add_argument("--to", type=Path)
    ap.add_argument("--add", action="append", default=[])
    ap.add_argument("--mean")
    ap.add_argument("--scale", type=float, default=1.0)
    ap.add_argument("--shuffle", action="store_true", help="update: shuffle the advantages, to see what noise alone does")
    ap.add_argument("--hold", type=int, default=4, help="scan: chunks held out together")
    ap.add_argument("--scales", default="1,3,6,12,24", help="scan: multiples of the mean update")
    ap.add_argument("--noise")
    ap.add_argument("--nscale", type=float, default=1.0)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    dev = device() if a.cmd in ("update", "big", "function", "heldout", "scan", "surrogate") else torch.device("cpu")
    {"update": cmd_update, "big": cmd_big, "function": cmd_function, "stats": cmd_stats, "gain": cmd_gain, "heldout": cmd_heldout, "scan": cmd_scan, "surrogate": cmd_surrogate, "mix": cmd_mix}[a.cmd](a, dev)


if __name__ == "__main__":
    main()
