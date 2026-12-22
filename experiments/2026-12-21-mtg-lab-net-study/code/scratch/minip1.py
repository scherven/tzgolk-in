"""CPU dry run of the p1 configurations on one chunk: do all of them train, evaluate and save?"""
import sys, time, json, os
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch
import net_study as S
torch.set_num_threads(2)
real = S.OUT
S.OUT = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/mini'); S.OUT.mkdir(exist_ok=True)
if not (S.OUT / "nets").exists(): os.symlink(real / "nets", S.OUT / "nets")
spec, cpu = S.load_spec(), torch.device('cpu')
st = S.Study(cpu)
g = S.Games([S.LAB / "sp-c08/c000"], spec, cpu, policy=True)
te = S.Games([S.LAB / "net-study/hold-c08/c000"], spec, cpu, policy=True)
print("loaded", g.n, te.n, flush=True)
st.cache = {("train", 1000, 0): g, "tune": te, "test": te}
only = sys.argv[1] if len(sys.argv) > 1 else ""
for c in json.load(open(real / "batches/p1.json")):
    if only and only not in c["name"]: continue
    cfg = {**S.CFG, **c, "games": 1000, "epochs": 0.3, "evals": 3, "blocks": 1, "name": "mini-" + c["name"]}
    if cfg["init"] != "c08": cfg["width"] = 64
    else: cfg["blocks"] = 6
    if cfg["arch"] == "tokens": cfg["tok"] = {**cfg["tok"], "d": 32, "layers": 1}
    t = time.time(); row = S.train(st, cfg, time.time() + 1e4)
    print(c["name"], {k: round(v, 4) for k, v in row["test"].items() if k[:2] in ("r2", "ms", "gv", "kl")}, "steps", row["steps"], round(time.time() - t, 1), "s", flush=True)
