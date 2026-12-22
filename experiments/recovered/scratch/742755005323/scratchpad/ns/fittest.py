"""CPU test of net_study_combat's comparison with made-up win chances whose change depends on the fight."""
import sys, time
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch
import net_study as S, net_study_combat as C
real = C.DIR
fake = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/fakecombat'); fake.mkdir(exist_ok=True)
rng = np.random.default_rng(0)
for n in ("sp-c000", "sp-c001"):
    d = dict(np.load(real / (n + ".npz")))
    if not (fake / (n + ".npz")).exists():
        (fake / (n + ".npz")).symlink_to(real / (n + ".npz"))
    r = {}
    for k in ("block", "attack"):
        nl = d[k + "_nlegal"]; off = np.r_[0, np.cumsum(nl)[:-1]]; row = np.repeat(np.arange(len(nl)), nl)
        m = off + d[k + "_act"]
        v = rng.uniform(-.5, .5, len(nl))
        f = d[k + "_facts"]
        eff = (0.05 * f[:, 2] - 0.05 * f[:, 3]) if k == "block" else (0.03 * f[:, 9] - 0.03 * f[:, 7])
        r[k + "_v"] = v; r[k + "_v2"] = v + eff[m] + rng.normal(0, .1, len(nl))
        r[k + "_lp"] = np.log(1 / nl)[row].astype(np.float32)
    np.savez(fake / ("v-" + n + ".npz"), **r)
C.DIR = fake
cpu = torch.device("cpu"); torch.set_num_threads(2)
sc = torch.tensor(S.load_spec()["obs_scale"], dtype=torch.float32)
for k in ("block", "attack"):
    tr, te = C.Moves(k, ["sp-c000"], cpu), C.Moves(k, ["sp-c001"], cpu)
    for w in ("today", "+raw", "+facts", "+worth" , "+no-worth"):
        t = time.time(); q, st = C.run(k, w, 1000, 0, tr, te, cpu, sc); s = C.score(te, q)
        print(k, w, "r2 %.3f gain_v %.2f gain_y %.2f kl %.3f" % (1 - s["se"].mean() / np.var(te.v2 - te.v), s["gain_v"].mean() * 50, s["gain_y"].mean() * 50, s["kl"].mean()), st, "steps", round(time.time() - t, 1), "s", len(q) == te.count.sum())
