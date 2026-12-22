"""CPU dry run of net_study_step.py on 1,000 + 1,000 games: runs, resumes, and 'sharper' is scored."""
import sys, time, os
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch
import net_study as S
import net_study_step as P, net_study_adv as V
torch.set_num_threads(2)
real = S.OUT
S.OUT = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/mini')
(S.OUT / "preds").mkdir(exist_ok=True)
for f in (S.OUT / "preds").glob("*"): f.unlink()
for f in ("adv_test.npz",): (S.OUT / f).unlink(missing_ok=True)
spec, cpu = S.load_spec(), torch.device('cpu')
st = S.Study(cpu)
g = S.Games([S.LAB / "sp-c08/c000"], spec, cpu, policy=True)
te = S.Games([S.LAB / "net-study/hold-c08/c000"], spec, cpu, policy=True)
st.cache = {("train", 1000, 0): g, "tune": te, "test": te}
P.PASSES = {1000: (1, 2)}
t = time.time(); print("stopped early:", not P.one(st, "fit", 1000, 0, 0), round(time.time() - t), "s", flush=True)
t = time.time(); print("resumed and done:", P.one(st, "fit", 1000, 0, time.time() + 1e4), round(time.time() - t), "s", flush=True)
t = time.time(); print("pg done:", P.one(st, "pg", 1000, 0, time.time() + 1e4), round(time.time() - t), "s", flush=True)
T = V.Test(); 
q = T.q(T.lp); e = T.eta(q, 0.02); print("sharper: eta", e, "KL", T.tilt(q, e)[1].mean(), "top moves changed", T.gains(q, 0.02)["moved"].mean())
V.report(["sharper", "s-fit-1000-s.-p2", "s-pg-1000-s.-p2", "s-pg-1000-s.-p2a"], 0.02)
print(S.memory())
