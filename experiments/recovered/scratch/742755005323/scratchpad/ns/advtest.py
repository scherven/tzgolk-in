"""CPU test of the "adv" task: a planted effect must be found, and none where there is none."""
import sys, time
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch
import net_study as S, net_study_adv as V
torch.set_num_threads(2)
d = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/real/c000')
spec, cpu = S.load_spec(), torch.device('cpu')
st = S.Study(cpu)
g, te = S.Games([d], spec, cpu, 0, 200, True), S.Games([d], spec, cpu, 200, 100, True)
S.OUT = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/out'); S.OUT.mkdir(exist_ok=True)
rng = np.random.default_rng(0)
for name, eff in (("planted", 0.3), ("nothing", 0.0)):
    for h in (g, te):
        T = st.teacher(h)
        # planted: a move whose features say "pass" (group 0) is worth eff
        f = h.afeat.flat[:, 0] > 0
        p = np.exp(T.flat) * f
        off = h.legal.off[:-1]
        c = f[off + h.act] - np.add.reduceat(p, off)
        a = (eff * c + rng.normal(0, .15, h.n)).astype(np.float32)
        h.extra["adv"] = (torch.from_numpy(a), np.zeros(h.n, np.float32), a)
        h.act_t = torch.from_numpy(h.act.astype(np.int64))
    st.cache = {("train", 200, 0): g, "tune": te, "test": te}
    cfg = {**S.CFG, "task": "adv", "boot": ["x", "y"], "lam": .9, "width": 64, "blocks": 1, "games": 200, "epochs": 6.0, "evals": 2, "batch": 512, "lr": 1e-3, "name": "adv-" + name, "inputs": "ents"}
    t = time.time(); row = S.train(st, cfg, time.time() + 1e3)
    print(name, {k: round(v, 4) for k, v in row["test"].items()}, "best epoch", row["best_epoch"], round(time.time() - t, 1), "s")
    if eff:  # what the planted effect should give at eta 8, by hand
        T = st.teacher(te); q = eff * (te.afeat.flat[:, 0] > 0); off = te.legal.off[:-1]; n = te.nlegal
        lw = T.flat + 8 * q; z = np.logaddexp.reduceat(lw, off); new = np.exp(lw - np.repeat(z, n))
        print("  best possible gain at eta 8:", ((new - np.exp(T.flat)) * q).sum() * 50 / 2 / 100, "points per player and game")
