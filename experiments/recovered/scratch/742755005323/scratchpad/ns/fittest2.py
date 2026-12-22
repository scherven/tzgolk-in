import sys, time
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch
import net_study as S, net_study_combat as C
C.DIR = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/fakecombat')
cpu = torch.device("cpu"); torch.set_num_threads(2)
sc = torch.tensor(S.load_spec()["obs_scale"], dtype=torch.float32)
tr = C.Moves("attack", ["sp-c000"], cpu)
F_ = [x for v in C.ATTACK_FACTS.values() for x in v]
print("fact columns", tr.part["facts"].shape[1], len(F_), "raw", tr.part["raw"].shape[1])
for w in ("today", "+sum", "+raw", "+facts", "+both", "+evasion", "+no-dies", "+target"):
    p = C.inputs("attack", w)
    n = sum(tr.part[a].shape[1] if c is None else len(c) for a, c in p)
    print(w, [(a, c) for a, c in p], n)
o = C.max if hasattr(C, "max") else None
