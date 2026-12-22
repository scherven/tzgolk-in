#!/usr/bin/env python3
"""How much of PPO's policy gradient is signal, and how much is noise?

Measures the gradient ppo.py follows (its nets, GAE and loss are imported from
selfplay/train) on self-play shards written by gen_selfplay.py. Games are
split at random into groups of 50; a group's gradient of the policy loss at
the collecting policy (ratio 1) is kept as a random projection (a balanced
count sketch, 4,096 numbers per layer), which preserves inner products without bias.
Inner products between DIFFERENT groups then estimate |true gradient|^2
without bias, and the groups' own norms give the noise (the "stats" command;
McCandlish et al. 2018 call their ratio the noise scale, or critical batch).

usage: python3.12 mtg/tools/ppo_noise.py parity --data DIR --net NET [--chunks 1]
       python3.12 mtg/tools/ppo_noise.py grads --data DIR --net NET --out DIR
              [--chunks 0-19] [--variants gae0.8,ent,...] [--critic FILE.npy-DIR]
       python3.12 mtg/tools/ppo_noise.py stats --out DIR [--by-block]
       python3.12 mtg/tools/ppo_noise.py worth --out DIR [--judge gae1.0] [--judge-out DIR]
              [--versus DIR:VARIANT] [--lr 3e-4] [--steps 60]

Every chunk's result is a file; a rerun skips chunks that are done.
Definitions: a group's gradient is
    g = 1/(games x mean decisions per game) x sum_t w_t grad log pi(a_t|s_t),
so the mean over groups is the gradient of ppo.py's mean-over-decisions loss.
Weights w_t are the advantages divided by their sd, as in ppo.py; "ent" is
the entropy bonus as it enters the loss (0.01 x its gradient).
The scaling must be measured on the games it is applied to (the default):
rare cards' weights with almost no gradient elsewhere blow up otherwise.
"Adam space" divides each parameter by the root mean square of the loss
gradient (that variant's policy loss + entropy bonus) of 50 games, about one
minibatch: what Adam's v converges to, so the vector is the update direction
Adam would take. It is measured on the same data (OUT/v-VARIANT.npy), so it
is defined the same way for old nets, whose optimiser state is gone.
"worth" asks whether the signal is worth anything: the first-order win-rate
change of the Adam steps along each variant's true gradient, judged by the
lambda = 1 gradient (unbiased whatever the critic says) and by the variant
itself. If the two agree, the critic's shortcuts don't mislead. All steps have
the same noise (Adam space), so a step with twice the real gain needs a
quarter of the games. --judge-out: take the judge from another critic's
gradients of the same games; --versus: the gradient to compare with.
A variant gae0.8@attack keeps only those decisions (see subset); the parts
add up to the whole.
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

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/train"))
import torch  # noqa: E402
import torch.nn.functional as F  # noqa: E402

from model import Net  # noqa: E402
from ppo import gae, margin_rel  # noqa: E402
from shards import DevRagged, Ragged, load_iteration  # noqa: E402

# The run whose state.pt (critic), spec and entity table are used; NOISE_RUN names another.
RUN = Path(os.environ.get("NOISE_RUN") or REPO / "mtg/data.nosync/runs/bridge-play")
POLICY = ("stem.", "blocks.", "ln_f.", "policy.", "sparse.", "ent1.", "ent_out.", "ent_ctx.", "ent_act.",
          "act_q.", "act1.", "act2.")
STOP = {"n": 0}


def on_signal(*_):
    STOP["n"] += 1
    if STOP["n"] > 1:
        os._exit(130)


def device():
    if os.environ.get("NOISE_DEVICE") == "cpu":  # small checks outside the GPU lane
        torch.set_num_threads(2)
        return torch.device("cpu")
    if torch.backends.mps.is_available():
        torch.mps.set_per_process_memory_fraction(0.25)
        return torch.device("mps")
    if torch.cuda.is_available():
        return torch.device("cuda")
    return torch.device("cpu")


def load_state():
    return torch.load(RUN / "state.pt", weights_only=False, map_location="cpu")


def load_net(path: str | None, dev, st=None):
    """The run's net with the critic of state.pt; `path` (an exported
    .safetensors) replaces the play-time tensors, None keeps state.pt's."""
    st = st or load_state()
    spec = json.loads((RUN / "spec.json").read_text())
    m = Net(spec, **st["arch"])
    m.load_state_dict(st["model"])
    if path:
        from safetensors.torch import load_file
        sd = load_file(path)
        miss, unexp = m.load_state_dict(sd, strict=False)
        assert not unexp, unexp
    m.set_entities(np.fromfile(RUN / "entities.f32", dtype=np.float32).reshape(spec["entity"]["n_rows"], -1))
    m.value_detach = True
    return m.to(dev).eval()


def policy_params(m):
    return [(n, p) for n, p in m.named_parameters() if n.startswith(POLICY) and p.numel()]


def block_of(name: str) -> str:
    """Parameter groups that get their own part of the sketch."""
    if name.startswith("blocks."):
        return "blocks." + name.split(".")[1]
    if name.startswith(("act", "ent_act", "ent_ctx")):
        return "action"
    return name


class Sketch:
    """Balanced count sketch, one part per parameter block (fixed by seed)."""

    def __init__(self, layout, dev, d=4096, seed=17):
        blocks, self.parts, out, off = {}, [], 0, 0
        for n, k in layout:
            blocks.setdefault(block_of(n), []).append((off, k))
            off += k
        g = torch.Generator().manual_seed(seed)
        for b, spans in blocks.items():
            idx = torch.cat([torch.arange(o, o + k) for o, k in spans])
            n = len(idx)
            db = min(d, n)
            k = -(-n // db)
            perm = torch.randperm(k * db, generator=g)
            idx = torch.cat([idx, torch.tensor([off])])[torch.where(perm < n, perm, n)]  # `off`: a zero
            sign = (torch.randint(0, 2, (k * db,), generator=g, dtype=torch.int8) * 2 - 1)
            self.parts.append((b, idx.to(torch.int32).to(dev), sign.to(dev), db, k, out))
            out += db
        self.d = out
        self.ranges = {b: (o, o + db) for b, _, _, db, _, o in self.parts}

    def __call__(self, v):
        v = torch.cat([v, v.new_zeros(1)])
        return torch.cat([(v[i.long()] * s).view(db, k).sum(1) for _, i, s, db, k, _ in self.parts])


class Chunk:
    """One gen_selfplay chunk on the device, with ppo.py's forward pass."""

    def __init__(self, d: Path, spec, dev):
        b = load_iteration(d, spec)
        self.b, self.dev, self.n = b, dev, len(b["act"])
        self.legal = DevRagged(Ragged(b["legal"].astype(np.int64), b["nlegal"]), dev)
        self.afeat = DevRagged(Ragged(b["afeat"], b["nlegal"]), dev)
        self.sp = DevRagged(Ragged(b["sp"], b["nsp"]), dev)
        self.obs = torch.from_numpy(b["obs"]).to(dev)
        self.hid = torch.from_numpy(b["hid"]).to(dev)
        self.act = torch.from_numpy(b["act"]).to(dev)
        self.real = margin_rel(b["score_rel"], b["n"])  # score_scale is 1

    def fwd(self, m, rows):
        """-> log-probs over the padded legal actions, their mask (ppo.py's fwd)."""
        sl = torch.from_numpy(rows).to(self.dev)
        ids_f, row, col, L = self.legal.take(rows, sl)
        ids = torch.zeros((len(rows), L), dtype=torch.int64, device=self.dev)
        ids[row, col] = ids_f
        mask = torch.zeros((len(rows), L), dtype=torch.bool, device=self.dev)
        mask[row, col] = True
        z = m.trunk(self.obs[sl], self.sp.take(rows, sl)[:2])
        lg = m.policy_logits(z, ids, mask, (self.afeat.take(rows, sl)[0], row, col))
        return F.log_softmax(lg, dim=1), mask, sl

    def critic(self, m, bs=16384):
        """The dense critic's margin, as ppo.py's v_m."""
        out = np.zeros(self.n, np.float32)
        with torch.no_grad():
            for i in range(0, self.n, bs):
                sl = slice(i, min(i + bs, self.n))
                zc = F.relu(m.dc_ln(m.dc_block(m.dc_stem(self.obs[sl].float() * m.obs_scale))))
                hid = F.relu(m.dc_hid(self.hid[sl].float() * m.hid_scale))
                c = m.dc2(F.relu(m.dc1(torch.cat([zc, hid], 1)))).cpu().numpy()
                out[sl] = margin_rel(c, self.b["n"][sl])
        return out

    def logp(self, m, bs=8192):
        lp_t, ent = np.zeros(self.n, np.float32), np.zeros(self.n, np.float32)
        with torch.no_grad():
            for i in range(0, self.n, bs):
                rows = np.arange(i, min(i + bs, self.n))
                lp, mask, sl = self.fwd(m, rows)
                lp_t[rows] = lp.gather(1, self.act[sl][:, None])[:, 0].cpu().numpy()
                ent[rows] = (-(lp.exp() * lp.masked_fill(~mask, 0)).sum(1)).cpu().numpy()
        return lp_t, ent


def chunk_dirs(data: Path, which: str | None):
    ds = [d for d in sorted(data.glob("c[0-9][0-9][0-9]")) if (d / "done").exists()]
    if which:
        lo, _, hi = which.partition("-")
        ds = [d for d in ds if int(lo) <= int(d.name[1:]) <= int(hi or lo)]
    return ds


def group_of_games(n_games: int, m: int, seed: int):
    """Random groups of m games: shards list games by finishing time (short
    ones first), so neighbours are not exchangeable."""
    p = np.random.default_rng(seed).permutation(n_games)
    g = np.full(n_games, -1)
    k = n_games // m
    g[p[:k * m]] = np.repeat(np.arange(k), m)
    return g, k


def subset(ch: Chunk, which: str):
    """Decision subsets for variants like gae0.8@attack: a decision kind of
    the spec, turnsA-B (game turns), or lastN (the seat's last N decisions)."""
    b = ch.b
    kinds = ["priority", "attack", "block", "mulligan", "target"]
    if which in kinds:
        return b["kind"] == kinds.index(which)
    if which.startswith("turns"):
        lo, hi = which[5:].split("-")
        return (b["obs"][:, 0] >= int(lo)) & (b["obs"][:, 0] <= int(hi))
    if which.startswith(("last", "notlast")):
        seat = b["game"] * 2 + b["mover"]
        cnt = np.bincount(seat)
        order = np.argsort(seat, kind="stable")
        rank = np.empty(ch.n, int)
        rank[order] = np.arange(ch.n) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        last = cnt[seat] - rank <= int(which.lstrip("notlas"))
        return ~last if which.startswith("not") else last
    raise SystemExit(f"unknown subset {which}")


def advantages(ch: Chunk, v, variants, seed):
    """Per variant, each decision's weight (before normalising)."""
    b = ch.b
    out = {}
    for name in dict.fromkeys(v.split("@")[0] for v in variants):
        if name.startswith("gae"):
            out[name], _ = gae(b["game"], b["mover"], ch.real, v, float(name[3:]))
        elif name.startswith("qgae"):  # needs --critic with q-cNNN.npy
            out[name] = q_gae(b["game"], b["mover"], ch.real, v, ch.q, float(name[4:]))
        elif name.startswith("tgae"):  # tgaeL: decay L per game turn; tgaeL_D: and D per decision inside a turn
            lt, _, ld = name[4:].partition("_")
            out[name] = turn_gae(b["game"], b["mover"], b["obs"][:, 0], ch.real, v, float(lt), float(ld or 1.0))
        elif name == "out":  # the outcome alone, no critic
            out[name] = ch.real.astype(np.float32)
        elif name == "null":  # control: no true gradient, the same noise
            s = np.random.default_rng(seed + 999).integers(0, 2, b["n_games"]) * 2 - 1
            a, _ = gae(b["game"], b["mover"], ch.real, v, 0.8)
            out[name] = a * s[b["game"]]
        elif name.startswith("search"):
            out[name] = np.zeros(ch.n, np.float32)
    return out


def q_gae(game, mover, real, v, q, lam):
    """Advantage from an action-value critic: (Q - V) of the action taken, plus lam x what came after it
    (the next decision's V, or the result, minus Q; then that decision's own advantage). lam 0: Q - V alone;
    lam 1: result - V, as gae at 1."""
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


def turn_gae(game, mover, turn, real, v, lam_turn, lam_dec=1.0):
    """GAE (gamma 1) whose lambda is lam_dec between two decisions of a seat in
    the same game turn and lam_turn x lam_dec when the next one is in a later
    turn. turn_gae(.., L, L') with lam_turn 1 is ppo.py's gae at L'."""
    order = np.lexsort((np.arange(len(game)), mover, game))
    adv = np.zeros(len(game), dtype=np.float32)
    g, m = game[order], mover[order]
    brk = np.flatnonzero((g[1:] != g[:-1]) | (m[1:] != m[:-1])) + 1
    for seq in np.split(order, brk):
        last = 0.0
        for j in range(len(seq) - 1, -1, -1):
            i = seq[j]
            if j == len(seq) - 1:
                nxt, lam = real[i], 0.0
            else:
                k = seq[j + 1]
                nxt, lam = v[k], lam_dec * (lam_turn if turn[k] != turn[i] else 1.0)
            last = (nxt - v[i]) + lam * last
            adv[i] = last
    return adv


def base_of(variant):
    return variant.split("@")[0]


def cmd_parity(a, dev):
    m = load_net(a.net, dev)
    for d in chunk_dirs(a.data, a.chunks):
        ch = Chunk(d, m.spec, dev)
        lp, ent = ch.logp(m)
        v = ch.critic(m)
        e = np.abs(lp - ch.b["logp"])
        ev = 1 - np.var(ch.real - v) / np.var(ch.real)
        print(f"{d.name}: {ch.n} decisions, |logp - recorded| max {e.max():.2e} mean {e.mean():.2e}; entropy {ent.mean():.4f}; critic EV {ev:.3f}", flush=True)
        if STOP["n"]:
            break


def norm_constants(a, dev, m, variants):
    """Mean and sd of each variant's advantage over all chunks (ppo.py
    normalises per iteration; the difference is a factor within 1%)."""
    f = a.out / "norm.json"
    old = json.loads(f.read_text()) if f.exists() else {}
    need = [v for v in dict.fromkeys(map(base_of, variants)) if v not in old and v != "ent"]
    if need:
        acc = {k: [0.0, 0.0, 0] for k in need}
        nd = ng = 0
        for d in chunk_dirs(a.data, a.chunks):
            ch = Chunk(d, m.spec, dev)
            v = critic_values(a, ch, d, m)
            for k, x in advantages(ch, v, need, int(d.name[1:])).items():
                acc[k][0] += float(x.astype(np.float64).sum()); acc[k][1] += float((x.astype(np.float64) ** 2).sum()); acc[k][2] += len(x)
            nd += ch.n; ng += ch.b["n_games"]
        for k, (s, s2, n) in acc.items():
            old[k] = [0.0, 1.0] if k.startswith("search") else [s / n, float(np.sqrt(s2 / n - (s / n) ** 2))]
        old["dec_per_game"] = nd / ng
        f.write_text(json.dumps(old))
    return old


def critic_values(a, ch, d, m):
    if a.critic:
        q = Path(a.critic) / f"q-{d.name}.npy"  # an action-value critic's Q of the action taken (qgae variants)
        ch.q = np.load(q).astype(np.float32) if q.exists() else None
        return np.load(Path(a.critic) / f"{d.name}.npy").astype(np.float32)
    return ch.critic(m)


ENT = 0.01


def search_objective(a, ch, m, rows, lp, mask, name):
    """Logged search targets (records.rs hastgt/target). log(target / policy
    that searched) = the search's scaled action values, up to a constant.
    search: cross-entropy to this net's policy improved by them (expert
    iteration); searchpg: the policy gradient with them as advantages."""
    if not hasattr(ch, "tgt"):
        ch.tgt = Ragged(ch.b["target"], ch.b["nlegal"])
        ch.m2 = load_net(a.target_net, ch.dev) if a.target_net else m
    f, r, c, _ = ch.tgt.take(rows)
    T = torch.zeros_like(lp)
    T[torch.from_numpy(r).to(ch.dev), torch.from_numpy(c).to(ch.dev)] = torch.from_numpy(f).to(ch.dev)
    has = torch.from_numpy(ch.b["hastgt"][rows].astype(np.float32)).to(ch.dev)
    with torch.no_grad():
        q = (T.clamp(min=1e-12).log() - ch.fwd(ch.m2, rows)[0].masked_fill(~mask, 0)) * mask
        l0 = lp.masked_fill(~mask, -1e9)
        pi = l0.exp()
        if name == "search":
            W = torch.softmax(l0 + q, 1) - pi
        else:
            W = pi * (q - (pi * q).sum(1, keepdim=True))
        W = W * has[:, None] * mask
    return (W * lp.masked_fill(~mask, 0)).sum()


def part(ch, name, adv, norm):
    """The decisions a variant NAME@WHICH keeps: a subset (see `subset`), or
    keepF: the share F of the chunk's decisions with the largest normalised
    |advantage| (ppo.py's --adv-keep, a chunk standing for an iteration)."""
    which = name.split("@")[1]
    if not which.startswith("keep"):
        return subset(ch, which)
    mu, sd = norm[base_of(name)]
    w = np.abs((adv[base_of(name)] - mu) / sd)
    keep = np.zeros(ch.n, bool)
    keep[np.argsort(-w, kind="stable")[:max(1, round(float(which[4:]) * ch.n))]] = True
    return keep


def group_grads(a, ch, m, params, adv, norm, variants, rows, denom):
    """Yields (variant, flat gradient) of one group's decisions."""
    lp, mask, sl = ch.fwd(m, rows)
    new = lp.gather(1, ch.act[sl][:, None])[:, 0]
    for vi, name in enumerate(variants):
        if name in ("search", "searchpg"):
            obj = search_objective(a, ch, m, rows, lp, mask, name)
        elif name == "ent":
            obj = -ENT * (lp.exp() * lp.masked_fill(~mask, 0)).sum()
        else:
            mu, sd = norm[base_of(name)]
            w = (adv[base_of(name)][rows] - mu) / sd
            if "@" in name:
                w = w * part(ch, name, adv, norm)[rows]
            obj = (new * torch.from_numpy(w.astype(np.float32)).to(ch.dev)).sum()
        gr = torch.autograd.grad(obj / denom, params, retain_graph=vi + 1 < len(variants), allow_unused=True)
        yield name, torch.cat([(x if x is not None else torch.zeros_like(p)).reshape(-1) for x, p in zip(gr, params)])


def loss_grad_rms(a, dev, m, params, norm, variants):
    """Per variant, the root mean square over groups of the whole loss
    gradient (its policy term + the entropy bonus), per parameter."""
    vs = [v for v in dict.fromkeys(map(base_of, variants)) if v != "ent"]
    need = [v for v in vs if not (a.out / f"v-{v}.npy").exists()]
    if need:
        tot, k_all, done = {v: 0 for v in need}, 0, []
        part = a.out / "v-part.npz"  # running sums, so a stopped pass goes on
        if part.exists():
            z = np.load(part)
            if list(z["need"]) == need:
                tot = {v: torch.from_numpy(z[v]).to(dev) for v in need}
                k_all, done = int(z["k"]), list(z["done"])

        def save_part():
            tmp = a.out / "v-part.tmp.npz"
            np.savez(tmp, need=need, k=k_all, done=done, **{v: t.cpu().numpy() for v, t in tot.items()})
            os.replace(tmp, part)
        denom = a.group * norm["dec_per_game"]
        for d in chunk_dirs(a.data, a.chunks):
            if d.name in done:
                continue
            ch, c = Chunk(d, m.spec, dev), int(d.name[1:])
            adv = advantages(ch, critic_values(a, ch, d, m), need, c)
            g, k = group_of_games(ch.b["n_games"], a.group, c)
            rg = g[ch.b["game"]]
            for j in range(k):
                it = group_grads(a, ch, m, params, adv, norm, ["ent", *need], np.flatnonzero(rg == j), denom)
                _, e = next(it)
                for name, vec in it:
                    tot[name] = tot[name] + (vec + e) ** 2
            k_all += k
            done.append(d.name)
            del ch, adv
            if dev.type == "mps":
                torch.mps.empty_cache()
            if len(done) % 5 == 0 or STOP["n"]:
                save_part()
            print(f"rms {d.name}", flush=True)
            if STOP["n"]:
                sys.exit(1)
        for v in need:
            np.save(a.out / "v.tmp.npy", (tot[v] / k_all).sqrt().cpu().numpy())
            os.replace(a.out / "v.tmp.npy", a.out / f"v-{v}.npy")
        part.unlink(missing_ok=True)
    r = {v: inv_or_zero(torch.from_numpy(np.load(a.out / f"v-{v}.npy")).to(dev)) for v in vs}
    r["ent"] = r.get("gae0.8", next(iter(r.values())))
    return r


def inv_or_zero(rms):
    return torch.where(rms > 1e-9, 1 / rms.clamp(min=1e-9), torch.zeros_like(rms))


def cmd_grads(a, dev):
    a.out.mkdir(parents=True, exist_ok=True)
    m = load_net(a.net, dev)
    variants = a.variants.split(",")
    pp = policy_params(m)
    params = [p for _, p in pp]
    layout = [[n, p.numel()] for n, p in pp]
    npar = sum(k for _, k in layout)
    norm = norm_constants(a, dev, m, variants)
    pinv = loss_grad_rms(a, dev, m, params, norm, variants)
    if a.rms_only:
        return
    sk = Sketch(layout, dev)
    meta = {"data": str(a.data), "net": a.net, "variants": variants, "group": a.group, "n_params": npar, "critic": a.critic,
            "layout": layout, "ranges": sk.ranges, "active": {v: int((x > 0).sum()) for v, x in pinv.items()}}
    (a.out / "meta.json").write_text(json.dumps(meta))
    keep = [v for v in (a.full or "").split(",") if v]
    for d in chunk_dirs(a.data, a.chunks):
        f = a.out / f"{d.name}.npz"
        if f.exists():
            continue
        if STOP["n"]:
            break
        t0 = time.time()
        ch = Chunk(d, m.spec, dev)
        c = int(d.name[1:])
        adv = advantages(ch, critic_values(a, ch, d, m), [v for v in variants if v != "ent"], c)
        g, k = group_of_games(ch.b["n_games"], a.group, c)
        rg = g[ch.b["game"]]
        raw = np.zeros((k, len(variants), sk.d), np.float32)
        pre = np.zeros((k, len(variants), sk.d), np.float32)
        full = {v: torch.zeros(npar, device=dev) for v in keep}
        denom = a.group * norm["dec_per_game"]
        for j in range(k):
            rows = np.flatnonzero(rg == j)
            for vi, (name, vec) in enumerate(group_grads(a, ch, m, params, adv, norm, variants, rows, denom)):
                raw[j, vi] = sk(vec).cpu().numpy()
                vec = vec * pinv[base_of(name)]
                pre[j, vi] = sk(vec).cpu().numpy()
                if name in full:
                    full[name] += vec / k
        tmp = f.with_name(f.name + ".tmp.npz")
        np.savez(tmp, raw=raw, pre=pre, **{"full_" + v: x.cpu().numpy().astype(np.float16) for v, x in full.items()})
        os.replace(tmp, f)
        del ch
        torch.mps.empty_cache() if dev.type == "mps" else None
        print(f"{d.name}: {k} groups x {len(variants)} gradients in {time.time() - t0:.1f}s", flush=True)


# ---- statistics ------------------------------------------------------------

def ustat(Ya, Yb=None, fold=None):
    """<G_a, G_b> from groups' gradients (rows), without the noise bias, and
    its jackknife sd over groups. fold: only pairs inside the same fold count
    (a cross-fitted critic has seen the outcomes of the other folds' games)."""
    Yb = Ya if Yb is None else Yb
    fold = np.zeros(len(Ya), int) if fold is None else np.asarray(fold)
    dg = np.einsum("ij,ij->i", Ya, Yb)
    tot, cnt = 0.0, 0
    cross, lost = np.zeros(len(Ya)), np.zeros(len(Ya))
    for f in np.unique(fold):
        i = np.flatnonzero(fold == f)
        Sa, Sb, k = Ya[i].sum(0), Yb[i].sum(0), len(i)
        tot += Sa @ Sb - dg[i].sum()
        cnt += k * (k - 1)
        # Leave one group out: drop its row and column of cross products.
        cross[i] = Ya[i] @ Sb + Yb[i] @ Sa - 2 * dg[i]
        lost[i] = 2 * (k - 1)
    loo = (tot - cross) / (cnt - lost)
    K = len(Ya)
    sd = np.sqrt((K - 1) / K * ((loo - loo.mean()) ** 2).sum())
    return tot / cnt, sd, dg.mean(), loo


def load_sketches(out: Path, space="pre"):
    """-> meta, groups x variants x sketch, and each group's fold."""
    meta = json.loads((out / "meta.json").read_text())
    fs = sorted(out.glob("c[0-9][0-9][0-9].npz"))
    parts = [np.load(f)[space] for f in fs]
    folds = {}
    if meta["critic"] and (Path(meta["critic"]) / "folds.json").exists():
        folds = json.loads((Path(meta["critic"]) / "folds.json").read_text())
    fold = np.concatenate([[folds.get(f.stem, 0)] * len(x) for f, x in zip(fs, parts)])
    return meta, np.concatenate(parts).astype(np.float64), fold


def report(name, y, m, fold=None):
    u, sd, diag, loo = ustat(y, None, fold)
    noise = (diag - u) * m  # trace of the per-game covariance
    C = y @ y.T
    off = C[~np.eye(len(y), dtype=bool)]
    deff = (diag - u) ** 2 / max(np.var(off), 1e-300)
    share = lambda N: u / (u + noise / N)
    lo, hi = u - 1.96 * sd, u + 1.96 * sd
    b = lambda x: noise / x if x > 0 else float("inf")
    print(f"{name:12s} {u:11.4e} {sd:9.1e} {u / sd:6.1f} {noise:11.4e} {b(u):10.0f} {b(hi):9.0f}-{b(lo):9.0f} {100 * share(1000):8.2f}% ({100 * hi / (hi + noise / 1000):6.2f}%) {share(10000):8.3f} {deff:7.0f}")


def cmd_stats(a, dev):
    for space in ("raw", "pre"):
        meta, Y, fold = load_sketches(a.out, space)
        m = meta["group"]
        print(f"== {a.out.name}, {'Adam' if space == 'pre' else 'raw'} space: {len(Y)} groups of {m} games")
        print(f"{'variant':12s} {'|G|^2':>11s} {'+-1sd':>9s} {'z':>6s} {'noise/game':>11s} {'B* games':>10s} {'(95%)':>19s} {'signal in 1k (upper)':>18s} {'cos 10k':>8s} {'d_eff':>7s}")
        vs = meta["variants"]
        for vi, name in enumerate(vs):
            report(name, Y[:, vi], m, fold)
        if "ent" in vs and "gae0.8" in vs:
            report("gae0.8+ent", Y[:, vs.index("gae0.8")] + Y[:, vs.index("ent")], m, fold)
        if a.by_block:
            for vi, name in enumerate(meta["variants"]):
                if name in ("gae0.8", "gae1.0", "ent"):
                    print(f"-- {name} by block")
                    for b, (lo, hi) in meta["ranges"].items():
                        report(b, Y[:, vi, lo:hi], m, fold)


def cmd_worth(a, dev):
    """See the module docstring. All numbers are cross products between
    disjoint groups of games, so noise adds no bias."""
    meta, R, fold = load_sketches(a.out, "raw")
    _, P, _ = load_sketches(a.out, "pre")
    norm = json.loads((a.out / "norm.json").read_text())
    vs = meta["variants"]
    sd = {v: (norm["gae0.8"][1] if v == "ent" else norm[base_of(v)][1]) for v in vs}
    pts = 100 / 4 * norm["dec_per_game"] / 2  # points of win rate per unit of <gradient of the mean advantage, step>
    if a.judge_out:
        jm, JR, jf = load_sketches(a.judge_out, "raw")
        if jf.any():
            fold = jf
        jn = json.loads((a.judge_out / "norm.json").read_text())
        J = JR[:, jm["variants"].index(a.judge)] * jn[base_of(a.judge)][1] * pts
        J = J[:len(R)]
    else:
        J = R[:, vs.index(a.judge)] * sd[a.judge] * pts
    step = a.lr * a.steps
    jse = lambda x: float(np.sqrt((len(x) - 1) / len(x) * ((x - x.mean()) ** 2).sum()))
    print(f"== {a.out.name}: {len(R)} groups; win-rate points of {a.steps} Adam steps at {a.lr:g} along each variant's TRUE gradient, first order")
    print(f"{'step along':16s} {'judged by ' + a.judge:>24s} {'judged by itself':>24s} {'real share of the signal':>28s} {'real gain / ' + (a.versus or 'the first row').split('/')[-1] + ' (95%)':>34s}")
    ref = None
    if a.versus:
        vd, vv = a.versus.rsplit(":", 1)
        vm, VP, _ = load_sketches(Path(vd), "pre")
        u, _, _, lu = ustat(J, VP[:len(J), vm["variants"].index(vv)] * step, fold)
        ref = (u, lu)
    for vi, v in enumerate(vs):
        if v == "null":
            continue
        S = P[:, vi] * step
        u, su, _, lu = ustat(J, S, fold)
        w, sw, _, lw = ustat(R[:, vi] * sd[v] * pts, S, fold)
        if ref is None:
            ref = (u, lu)
        r, q = lu / lw, lu / ref[1]
        print(f"{v:16s} {u:+12.2f} +- {1.96 * su:7.2f} {w:+13.2f} +- {1.96 * sw:6.2f} {u / w:16.2f} +- {1.96 * jse(r):5.2f} {u / ref[0]:20.2f} +- {1.96 * jse(q):5.2f}")


def main():
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=("parity", "grads", "stats", "worth"))
    ap.add_argument("--data", type=Path)
    ap.add_argument("--net")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--chunks", default=None)
    ap.add_argument("--variants", default="gae0.8,gae0.0,gae0.5,gae0.95,gae1.0,out,ent,null")
    ap.add_argument("--critic", default=None, help="directory of cNNN.npy value estimates to use instead of the net's critic")
    ap.add_argument("--group", type=int, default=50)
    ap.add_argument("--full", default="", help="variants whose whole Adam-space gradient is also kept, one float16 vector per chunk")
    ap.add_argument("--rms-only", dest="rms_only", action="store_true", help="stop after measuring the Adam scaling (splits a long job)")
    ap.add_argument("--target-net", dest="target_net", default=None, help="the net whose search made the logged targets")
    ap.add_argument("--judge", default="gae1.0")
    ap.add_argument("--judge-out", dest="judge_out", type=Path, default=None)
    ap.add_argument("--versus", default=None)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--steps", type=int, default=60)
    ap.add_argument("--by-block", dest="by_block", action="store_true")
    a = ap.parse_args()
    dev = device() if a.cmd in ("parity", "grads") else torch.device("cpu")
    {"parity": cmd_parity, "grads": cmd_grads, "stats": cmd_stats, "worth": cmd_worth}[a.cmd](a, dev)


if __name__ == "__main__":
    main()
