"""How often an attack at a planeswalker is offered, and what c08 does with it; and what share of attacks / blocks have more possible creatures than the list offers."""
import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np
import net_study_combat as C
n = w = chose = base = 0
gains = []
for f in sorted(C.DIR.glob("*-c0*.npz")):
    if f.name.startswith("v-"):
        continue
    d = np.load(f)
    nl = d["attack_nlegal"]
    off = np.r_[0, np.cumsum(nl)[:-1]]
    pw = d["attack_raw"][:, -1] > 0
    row = np.repeat(np.arange(len(nl)), nl)
    has = np.bincount(row, pw) > 0
    c = pw[off + d["attack_act"]]
    att = d["attack_npair"][off + d["attack_act"]] > 0
    n += len(nl); w += has.sum(); chose += (c & has).sum(); base += (att & has).sum()
print("attack decisions", n, "with a planeswalker to attack", w, "share %.4f" % (w / n), "; c08 attacked in", base, "of them, at the planeswalker in", chose)
