"""The policy side of net_study.py: how much better could c08 play after
learning from logged games, and what does that depend on?

A policy step needs one thing: which of the legal moves does better than c08's
average choice here. For every decision, A = (what then happened) - (what was
expected), with the win chances of two value nets that never saw the game
(cfg "boot": each trained on the other half of the training games) and a
TD(lambda) return (cfg "lam"). The task "adv" fits

    A  ~  base(state) + q(state, move) - sum over moves of c08's chance x q

with q from the policy head. The last two terms average to zero under c08's
own choices, whose chances are recorded, so q can only learn what a move
changes, not how good the state is.

Score, on games never trained on. A run gives a direction q (one number per
legal move); the new policy is c08's chance x exp(eta x q), with eta set so
that the mean KL from c08 is the same for every run. It is valued with the
moves c08 happened to make:

  sampled  the player that draws its moves: weight = new chance / old chance
  top      the player that takes its top move: only decisions where the top
           move changes count, weighted by 1 / c08's chance of the played move

each with A (precise, trusts the value nets) and with the game's own result
(noisy, trusts nothing). First order: one changed decision at a time, summed
over the game. "sharper" is the reference direction q = log of c08's own
chances: c08 merely made less random.

    python3.12 mtg/tools/net_study_adv.py REF NAME... [--kl 0.02]
        NAME may be a regular expression: its runs are averaged (seeds)
    python3.12 mtg/tools/net_study_adv.py NAME --export OUT --eta X
        c08 + X x q as a playable net (runs on c08's frozen trunk)
"""
import argparse
import json
import re

import numpy as np
import torch
import torch.nn.functional as F


def values(st, g, names: list[str], which: str) -> np.ndarray:
    """Expected result (-1..1) of the mover, from the nets that never saw the game."""
    import net_study as S
    ps = []
    for name in names:
        c = torch.load(S.OUT / "nets" / f"{name}.pt", map_location="cpu", weights_only=False)["cfg"]

        def ask(name=name):
            cfg, m = S.load_saved(st, name)
            return S.predict(m, cfg, g)["p"]
        ps.append((c, 2 * S.cached(g, name, False, ask).astype(np.float32) - 1))
    if which != "train":
        return (ps[0][1] + ps[1][1]) / 2
    # Net k saw games k x n .. (k + 1) x n: use the other one on those.
    v, done = np.zeros(g.n, np.float32), np.zeros(g.n, bool)
    span = [(c["seed"] * c["games"], (c["seed"] + 1) * c["games"]) for c, _ in ps]
    assert span[0][1] <= span[1][0] or span[1][1] <= span[0][0]
    for k in (0, 1):
        ok = ~((g.game >= span[k][0]) & (g.game < span[k][1]))
        v[ok], done[ok] = ps[k][1][ok], True
    assert done.all()
    return v


class Adv:
    def __init__(self, st, cfg):
        self.st, self.cfg, self.sd = st, cfg, None

    def prepare(self, g, which: str = "train"):
        """The targets of a set of games -> (A on the device, V, A)."""
        key = ("adv", tuple(self.cfg["boot"]), self.cfg["lam"])
        if key not in g.extra:
            from net_study_aux import td_targets
            v = values(self.st, g, self.cfg["boot"], which)
            a = td_targets(g, v, self.cfg["lam"]) - v
            g.extra[key] = (torch.from_numpy(a).to(self.st.dev), v, a)
            g.act_t = torch.from_numpy(g.act.astype(np.int64)).to(self.st.dev)
            if which == "test":
                write_test(g, self.st.teacher(g), a, v)
        if self.sd is None:
            assert which == "train"
            self.sd = float(g.extra[key][2].std())
        return g.extra[key]

    def parts(self, model, g, rows, r, z, teacher):
        """-> base, q of every legal move [B, L], c08's log chances, the moves."""
        lg, M = model.logits(g, rows, r, z)
        base = model.net.value2(F.relu(model.net.value1(z)))[:, 0]
        return base, lg.masked_fill(~M.mask, 0.0)[:-1], M.spread(teacher.on_dev)[:-1], M

    def loss(self, model, g, rows, r, z, teacher):
        base, q, lp, _ = self.parts(model, g, rows, r, z, teacher)
        qa = q.gather(1, g.act_t[r][:, None])[:, 0] - (lp.exp() * q).sum(1)
        return F.mse_loss(base + qa, self.prepare(g)[0][r] / self.sd)

    @torch.no_grad()
    def evaluate(self, model, g, teacher, full: bool, bs: int = 8192) -> dict:
        """-> squared errors per decision with and without q; full: also q per legal move."""
        A = self.prepare(g)[0]
        model.eval()
        order = np.arange(g.n)
        if hasattr(model, "order"):
            from net_study_tokens import load_tokens
            order, bs = np.argsort(load_tokens(g)["n"], kind="stable"), 4096
        out = {"se": np.zeros(g.n, np.float32), "se0": np.zeros(g.n, np.float32)}
        if full:
            out["q"] = np.zeros(len(g.legal.flat), np.float32)
        for i in range(0, g.n, bs):
            rows = order[i:i + bs]
            r = torch.from_numpy(rows).to(g.dev)
            base, q, lp, M = self.parts(model, g, rows, r, model.z(g, rows, r, False), teacher)
            base, q, me = base * self.sd, q * self.sd, g.act_t[r][:, None]
            q = q - (lp.exp() * q).sum(1, keepdim=True)
            out["se"][rows] = ((A[r] - base - q.gather(1, me)[:, 0]) ** 2).cpu().numpy()
            out["se0"][rows] = ((A[r] - base) ** 2).cpu().numpy()
            if full:
                M.store(out["q"], q)
        model.train()
        return out


def summary(o: dict, a: np.ndarray) -> tuple[dict, dict]:
    """-> (numbers for the results row, arrays to save)."""
    v = float(((a - a.mean()) ** 2).mean())
    t = Test()
    m = t.gains(t.q(o["q"]), 0.02)
    row = {"mse": float(o["se"].mean()), "r2": 1 - float(o["se"].mean()) / v, "r2q": float(o["se0"].mean() - o["se"].mean()) / v,
           **{k: float(t.per_game(m[k]).mean()) for k in ("v", "y", "top_v", "top_y")}, "eta": m["eta"]}
    return row, {"q": o["q"].astype(np.float16), "se": o["se"].astype(np.float16), "se0": o["se0"].astype(np.float16)}


# ── scoring directions, from files alone ────────────────────────────────────

def write_test(g, teacher, a, v):
    import net_study as S
    f = S.OUT / "adv_test.npz"
    if not f.exists():
        tmp = f.with_name("adv_test.tmp.npz")
        np.savez(tmp, lp=teacher.flat, act=g.act, nlegal=g.nlegal, kind=g.kind.astype(np.int8), game=g.game, turn=g.turn, a=a, v=v, y=g.y)
        tmp.rename(f)


class Test:
    """The test decisions: c08's chances, what was played, what came of it."""

    def __init__(self, lam: float | None = None):
        """lam: judge by TD(lam) returns instead of the ones the runs were fitted to."""
        import net_study as S
        with np.load(S.OUT / "adv_test.npz") as z:
            self.__dict__ |= {k: z[k] for k in z.files}
        if lam is not None:
            from types import SimpleNamespace
            from net_study_aux import td_targets
            with np.load(S.OUT / "test.npz") as z:
                assert (z["game"] == self.game).all() and (z["y"] == self.y).all()
                self.a = td_targets(SimpleNamespace(n=len(self.y), y=self.y, mover=z["mover"], game=self.game), self.v, lam) - self.v
        n = self.nlegal.astype(np.int64)
        self.cnt, self.off = n, np.r_[0, np.cumsum(n)[:-1]]
        self.lp, self.mine = self.lp.astype(np.float64), self.off + self.act
        self.a, self.yv = self.a.astype(np.float64), (self.y - self.v).astype(np.float64)
        _, self.gi = np.unique(self.game, return_inverse=True)
        self.G = self.gi.max() + 1
        self.top0 = self.top(self.lp)

    def top(self, x):
        """Place of the first largest entry of every decision."""
        i = np.flatnonzero(x == np.repeat(np.maximum.reduceat(x, self.off), self.cnt))
        return i[np.searchsorted(i, self.off)]

    def q(self, x):
        """A direction, centred on c08's average choice."""
        x = np.asarray(x, np.float64)
        return x - np.repeat(np.add.reduceat(np.exp(self.lp) * x, self.off), self.cnt)

    def tilt(self, q, eta):
        """-> new log chances, KL per decision."""
        lw = self.lp + eta * q
        m = np.repeat(np.maximum.reduceat(lw, self.off), self.cnt)
        new = lw - m - np.repeat(np.log(np.add.reduceat(np.exp(lw - m), self.off)), self.cnt)
        return new, np.add.reduceat(np.exp(new) * (new - self.lp), self.off)

    def eta(self, q, kl: float) -> float:
        """The step size with this mean KL."""
        lo, hi = 0.0, 1.0
        while self.tilt(q, hi)[1].mean() < kl:
            lo, hi = hi, hi * 4
            if hi > 1e9:
                return 0.0
        lo = lo or hi / 1e6
        for _ in range(18):
            mid = np.sqrt(lo * hi)
            lo, hi = (mid, hi) if self.tilt(q, mid)[1].mean() < kl else (lo, mid)
        return float(np.sqrt(lo * hi))

    def gains(self, q, kl: float, eta: float | None = None) -> dict:
        """Per decision, in units of the result (-1..1): what the step is worth."""
        eta = self.eta(q, kl) if eta is None else eta
        new, k = self.tilt(q, eta)
        w = np.exp(new[self.mine] - self.lp[self.mine]) - 1
        top = self.top(self.lp + eta * q)
        u = ((self.mine == top).astype(float) - (self.mine == self.top0)) / np.exp(self.lp[self.mine])
        return {"v": w * self.a, "y": w * self.yv, "top_v": u * self.a, "top_y": u * self.yv, "kl": k, "moved": top != self.top0, "eta": eta}

    def per_game(self, x):
        """Per game: points of win rate per player and game."""
        return np.bincount(self.gi, x, self.G) * 25


def load_q(t: Test, pattern: str) -> list[np.ndarray]:
    import net_study as S
    if pattern == "sharper":
        return [t.q(t.lp)]
    names = sorted(f.stem for f in (S.OUT / "preds").glob("*.npz") if re.fullmatch(pattern, f.stem))
    if not names:
        raise SystemExit(f"no run called {pattern}")
    return [t.q(np.load(S.OUT / "preds" / f"{n}.npz")["q"]) for n in names]


def report(patterns: list[str], kl: float, kinds: bool = True, lam: float | None = None):
    t = Test(lam)
    rng = np.random.default_rng(5)
    B = 2000
    W = rng.multinomial(t.G, np.full(t.G, 1 / t.G), size=B).astype(np.float64) / t.G
    ci = lambda b: "[%+.2f, %+.2f]" % tuple(np.percentile(b, [2.5, 97.5]))
    KEYS = (("v", "sampled, value nets"), ("y", "sampled, results"), ("top_v", "top move, value nets"), ("top_y", "top move, results"))
    print(f"{t.G} test games, {len(t.a)} decisions. A step of mean KL {kl:g} from c08, in points of win rate per player and game (first order); 95% by resampling games and seeds")
    ref = None
    for p in patterns:
        gs = [t.gains(q, kl) for q in load_q(t, p)]
        k = len(gs)
        pick = np.stack([np.bincount(rng.integers(0, k, k), minlength=k) for _ in range(B)]) / k if k > 1 else np.ones((B, 1))
        line, res = f"{p[:34]:34s} x{k} ", {}
        for key, name in KEYS:
            x = np.stack([t.per_game(g[key]) for g in gs])  # [seeds, games]
            res[key] = (x.mean(), (W @ x.T * pick).sum(1))
            line += f"| {name} {res[key][0]:+.2f} {ci(res[key][1])}"
            if ref:
                line += f" (diff {res[key][0] - ref[key][0]:+.2f} {ci(res[key][1] - ref[key][1])})"
            line += " "
        print(line + f"| top move changes in {100 * np.mean([g['moved'].mean() for g in gs]):.1f}%, eta {np.mean([g['eta'] for g in gs]):.3g}")
        if kinds:
            print(" " * 38 + "by kind, value nets, sampled / top: " + ", ".join(
                f"{n} {np.mean([g['v'][t.kind == i].sum() for g in gs]) / t.G * 25:+.2f} / {np.mean([g['top_v'][t.kind == i].sum() for g in gs]) / t.G * 25:+.2f}"
                for i, n in enumerate(("priority", "attack", "block", "mulligan", "target"))))
        ref = ref or res


def export_step(name: str, eta: float, out: str):
    """c08 plus one policy step as a playable net: c08's logits + eta x q, for
    a run on c08's own frozen trunk (init "c08", freeze 1, inputs "full").
    The two move heads stand side by side in one head of twice the size."""
    import net_study as S
    from safetensors import safe_open
    from safetensors.torch import save_file
    row = {r["cfg"]["name"]: r for r in map(json.loads, (S.OUT / "results.jsonl").read_text().splitlines())}[name]
    q = {k[4:]: v.float() for k, v in torch.load(S.OUT / "nets" / f"{name}.pt", map_location="cpu", weights_only=False)["model"].items() if k.startswith("net.")}
    assert row["cfg"]["freeze"] and row["cfg"]["init"] == "c08" and row["cfg"]["inputs"] == "full" and not row["cfg"].get("facts")
    with safe_open(str(S.C08), "pt") as f:
        sd, meta = {k: f.get_tensor(k).clone() for k in f.keys()}, dict(f.metadata())
    for k in ("stem.weight", "ent1.weight", "sparse.weight", "ln_f.weight"):
        assert (sd[k] - q[k]).abs().max() < 1e-3, f"{k} moved"  # the saved run is in half precision
    m = eta * row["adv_sd"]
    for k in ("policy.weight", "policy.bias"):
        sd[k] += m * q[k]
    for k in ("act1", "ent_act"):
        for w in (".weight", ".bias"):
            sd[k + w] = torch.cat([sd[k + w], q[k + w]])
    sd["act2.weight"] = torch.block_diag(sd["act2.weight"], q["act2.weight"])
    sd["act2.bias"] = torch.cat([sd["act2.bias"], q["act2.bias"]])
    for w in (".weight", ".bias"):
        sd["act_q" + w] = torch.cat([sd["act_q" + w], m * q["act_q" + w]])
    save_file({k: v.contiguous() for k, v in sd.items()}, out, metadata={**meta, "note": f"c08 + {eta:g} x {name}"})
    print(out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("names", nargs="+")
    ap.add_argument("--kl", type=float, default=0.02)
    ap.add_argument("--lam", type=float, help="judge by TD(LAM) returns (default: the 0.9 the runs were fitted to)")
    ap.add_argument("--export", help="write c08 + ETA x this run's scores as a net")
    ap.add_argument("--eta", type=float, default=16.0)
    a = ap.parse_args()
    if a.export:
        export_step(a.names[0], a.eta, a.export)
    else:
        report(a.names, a.kl, lam=a.lam)
