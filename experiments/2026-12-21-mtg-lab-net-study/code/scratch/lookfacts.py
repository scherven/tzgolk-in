"""Print a few attack and block decisions with their facts, to check by eye."""
import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np
import torch
import net_study as S
import net_study_combat as C
from net_study_tokens import COL, load_tokens
sys.path.insert(0, str(S.REPO / "mtg/tools"))
import departures
spec = S.load_spec()
V = departures.vocab(spec)
c = S.LAB / "sp-c08/c000"
g = S.Games([c], spec, torch.device("cpu"), 0, 60, True)
t = load_tokens(g)
T, tn, toff, ids = t["f"].numpy().astype(int), t["n"], t["off"].numpy(), t["id"].numpy()
d = dict(np.load(C.DIR / "sp-c000.npz"))
KW = ["Fly", "FS", "DS", "DT", "LL", "Vig", "Trm"]
def show(o):
    return "%s%s %d/%d%s%s" % (V[ids[o]] if ids[o] < len(V) else ids[o], "" if T[o, COL["mine"]] else "(opp)", T[o, COL["power"]], T[o, COL["tough"]], " dmg%d" % T[o, COL["damage"]] if T[o, COL["damage"]] else "",
                             " " + ",".join(k for i, k in enumerate(KW) if T[o, COL["kwa"]] >> i & 1) if T[o, COL["kwa"]] else "")
rng = np.random.default_rng(int(sys.argv[1]) if len(sys.argv) > 1 else 0)
for kind, F in (("block", C.BLOCK_FACTS), ("attack", C.ATTACK_FACTS)):
    names = [x for v in F.values() for x in v]
    rows = d[kind + "_rows"]
    off = np.r_[0, np.cumsum(d[kind + "_nlegal"])]
    ok = np.flatnonzero(rows < g.n)
    ok = ok[(d[kind + "_npair"][off[ok]] >= 0) & (d[kind + "_nlegal"][ok] >= 3)]
    for i in rng.choice(ok, 3, replace=False):
        r = rows[i]
        o = np.arange(toff[r], toff[r] + tn[r])
        cr = o[(T[o, 0] == 1) & ((T[o, COL["types"]] & 1) > 0)]
        print("\n==", kind, "row", r, "life", g.life[r], "| mine:", "; ".join(show(x) + (" T" if T[x, 3] else "") for x in cr if T[x, 1]), "| theirs:", "; ".join(show(x) + (" T" if T[x, 3] else "") + (" ATT" if T[x, 12] else "") for x in cr if not T[x, 1]),
              "| after", d[kind + "_after"][i], "flip", d[kind + "_flip"][i])
        for m in range(off[i], off[i + 1]):
            a = d[kind + "_mv"][m]
            p0 = t["pair_off_t"].numpy()[a]
            pr = t["pair_t"].numpy()[p0:p0 + max(1, d[kind + "_npair"][m])] if d[kind + "_npair"][m] else []
            what = ", ".join("%s -> %s" % (show(toff[r] + x), show(toff[r] + y) if y >= 0 else "player") for x, y in pr) or "none"
            print("  *" if m - off[i] == d[kind + "_act"][i] else "   ", what, "|", ", ".join("%s %g" % (n, v) for n, v in zip(names, d[kind + "_facts"][m]) if v), "| total", d[kind + "_total"][m])
