"""How should one policy update be made from logged games? c08 is the start of
every arm; they differ in the number of games, in the loss, and in how often
the games are gone through.

  pg    the play run's own update (selfplay/train/ppo.py): PPO's clipped loss
        on normalised advantages, entropy bonus 0.01, Adam 3e-4, batches of 4,096
  fit   the same net, optimiser and batches, but the net learns what each move
        is worth (net_study_adv.py), starting from "no move is better"

Both use the same advantages (TD(0.9) over value nets that never saw the
game). After each of its passes an arm's direction is saved: log(new chance /
c08's chance) for pg, the move values for fit. net_study_adv.py then takes the
same size of step (mean KL) along every direction and values it on 4,000
other games, so the numbers compare directions, not step sizes.

    ... run [--minutes 13] [--only REGEX]      (gpu lane; resumes)
    ... list                                   what is done
    then: net_study_adv.py REF 's-pg-1000-s.-p3' 's-fit-1000-s.-p3' ...
Names: s-LOSS-GAMES-sSEED-pPASSES[a] (a: averaged weights).
"""
from __future__ import annotations

import argparse
import os
import re
import signal
import time

import numpy as np
import torch
import torch.nn.functional as F

import net_study as S
from net_study_adv import Adv, Test, write_test

PASSES = {1000: (1, 3, 10), 4000: (1, 3, 6), 18000: (1, 3, 6)}
SEEDS = {1000: 6, 4000: 4, 18000: 2}
CLIP, ENT, LR, BATCH = 0.2, 0.01, 3e-4, 4096


def arms():
    """The first four seeds of the small arms come before a second 18,000."""
    first = [(18000, 0)] + [(1000, s) for s in range(4)] + [(4000, s) for s in range(3)]
    rest = [(n, s) for n in (18000, 4000, 1000) for s in range(SEEDS[n]) if (n, s) not in first]
    for n, s in first + rest:
        for loss in ("fit", "pg"):
            yield loss, n, s


@torch.no_grad()
def direction(model, loss: str, adv: Adv, g, teacher, bs: int = 8192) -> np.ndarray:
    model.eval()
    if loss == "fit":
        q = adv.evaluate(model, g, teacher, True, bs)["q"]
    else:
        q = np.zeros(len(g.legal.flat), np.float32)
        for i in range(0, g.n, bs):
            rows = np.arange(i, min(g.n, i + bs))
            r = torch.from_numpy(rows).to(g.dev)
            lg, M = model.logits(g, rows, r, model.z(g, rows, r, False))
            M.store(q, F.log_softmax(lg, 1) - M.spread(teacher.on_dev))
    model.train()
    return q


def one(st: S.Study, loss: str, n: int, seed: int, deadline: float) -> bool:
    """Train one arm, saving its direction after each listed pass; False if it
    had to stop early (it resumes after its last saved pass)."""
    name = f"s-{loss}-{n}-s{seed}"
    pred, ck = S.OUT / "preds", S.OUT / "ckpt" / f"{name}.pt"
    pred.mkdir(exist_ok=True); ck.parent.mkdir(exist_ok=True)
    first = seed if n < 18000 else 0  # different games per seed where there are enough, else another order
    tr, te = st.games("train", n, first, True), st.games("test", policy=True)
    T, U = st.teacher(tr), st.teacher(te)
    cfg = {**S.CFG, "task": "adv" if loss == "fit" else "pg", "name": name, "init": "c08", "inputs": "full", "seed": seed, "boot": ["a-half0", "a-half1"], "lam": 0.9}
    adv = Adv(st, cfg)
    a = adv.prepare(tr)[2]
    adv.prepare(te, "test")
    A = torch.from_numpy(((a - a.mean()) / a.std()).astype(np.float32)).to(st.dev)
    old = torch.from_numpy(T.flat[tr.legal.off[:-1] + tr.act]).to(st.dev)
    model = S.make(cfg, st.spec, st.dev)
    params = [p for k, p in model.named_parameters() if loss == "fit" or not k.startswith(("net.value", "net.critic", "net.aux", "net.hid", "net.hsparse"))]
    opt = torch.optim.Adam(params, lr=LR)
    ema, done, step = {k: v.detach().clone() for k, v in model.state_dict().items()}, 0, 0
    if ck.exists():
        s = torch.load(ck, map_location=st.dev, weights_only=False)
        model.load_state_dict(s["model"]); opt.load_state_dict(s["opt"]); ema, done, step = s["ema"], s["done"], s["step"]
    last = PASSES[n][-1]

    def save(tag):
        q = direction(model, loss, adv, te, U)
        tmp = pred / f"{name}-{tag}.tmp.npz"
        np.savez(tmp, q=q.astype(np.float16))
        os.replace(tmp, pred / f"{name}-{tag}.npz")

    model.train()
    for ep in range(done, last):
        perm = np.random.default_rng([seed, ep, 7]).permutation(tr.n)
        for i in range(0, tr.n, BATCH):
            rows = perm[i:i + BATCH]
            r = torch.from_numpy(rows).to(st.dev)
            z = model.z(tr, rows, r, True)
            if loss == "fit":
                obj = adv.loss(model, tr, rows, r, z, T)
            else:
                lg, M = model.logits(tr, rows, r, z)
                lp, mask = F.log_softmax(lg, 1)[:-1], M.mask[:-1]
                ratio = torch.exp(lp.gather(1, tr.act_t[r][:, None])[:, 0] - old[r])
                ent = -(lp.exp() * lp.masked_fill(~mask, 0)).sum(1).mean()
                obj = -torch.min(ratio * A[r], ratio.clamp(1 - CLIP, 1 + CLIP) * A[r]).mean() - ENT * ent
            opt.zero_grad(set_to_none=True)
            obj.backward()
            torch.nn.utils.clip_grad_norm_(params, 1.0)
            opt.step()
            step += 1
            with torch.no_grad():
                torch._foreach_lerp_(list(ema.values()), list(model.state_dict().values()), 1 - (1 - 1 / step) ** 9)
        if ep + 1 in PASSES[n]:
            save(f"p{ep + 1}")
        if ep + 1 == last:
            model.load_state_dict(ema)
            save(f"p{last}a")
            if ck.exists():
                ck.unlink()
            return True
        if S.STOP["now"] or time.time() > deadline:
            torch.save({"model": model.state_dict(), "opt": opt.state_dict(), "ema": ema, "done": ep + 1, "step": step}, ck.with_suffix(".tmp"))
            os.replace(ck.with_suffix(".tmp"), ck)
            return False
    return True


def finished(loss, n, s) -> bool:
    return (S.OUT / "preds" / f"s-{loss}-{n}-s{s}-p{PASSES[n][-1]}a.npz").exists()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["run", "list"])
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    ap.add_argument("--minutes", type=float, default=13)
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, S.on_signal)
    signal.signal(signal.SIGINT, S.on_signal)
    todo = [x for x in arms() if re.search(a.only, "s-%s-%d-s%d" % x)]
    if a.cmd == "list":
        for x in todo:
            print("s-%s-%d-s%d" % x, "done" if finished(*x) else "open")
        return
    st, end = S.on_device(a), time.time() + a.minutes * 60
    todo = [x for x in todo if not finished(*x)]
    test = None
    for i, x in enumerate(todo):
        if S.STOP["now"] or time.time() > end:
            break
        t0 = time.time()
        ok = one(st, *x, end)
        test = test or Test()
        out = []
        for p in PASSES[x[1]]:
            f = S.OUT / "preds" / ("s-%s-%d-s%d-p%d.npz" % (*x, p))
            if f.exists():
                g = test.gains(test.q(np.load(f)["q"]), 0.02)
                out.append(f"p{p} " + " ".join(f"{k} {test.per_game(g[k]).mean():+.2f}" for k in ("v", "y", "top_v")))
        print("s-%s-%d-s%d" % x, " | ".join(out), f"| {time.time() - t0:.0f} s, {S.memory()}" + ("" if ok else ", stopped, resumes"), flush=True)
        torch.mps.empty_cache()
    left = sum(not finished(*x) for x in todo)
    print(f"{left} left" if left else "all done")


if __name__ == "__main__":
    main()
