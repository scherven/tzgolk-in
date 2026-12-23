"""Does going with each rule beat going against it, in games of a net that never saw the floor?
usage: python follow_or_not.py DATA_DIR CRIT_DIR
For every step where a rule applies (same definitions from the fact bytes as counts2.py of 2026-12-22-mtg-floor-open-measures;
the Rust rules add a few exclusions the bytes can't show), the mean of (result - V before the step), in margin units
(win +2, loss -2), V cross-fitted, split by whether the net went with the rule or against it. A positive difference says the
rule's side did better than the critic expected, relative to the other side. Not a controlled test: the net chose."""
import json, sys
from pathlib import Path
import numpy as np
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration
from ppo import margin_rel
data, crit = Path(sys.argv[1]), Path(sys.argv[2]); spec = json.loads((data / "spec.json").read_text()); L = 72
G = {}
def add(name, applies, against, adv, game):
    g = G.setdefault(name, {"with": [], "against": []})
    g["with"].append(adv[applies & ~against]); g["against"].append(adv[applies & against])
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); af = b["afeat"]; nl = b["nlegal"]; n = len(nl); off = np.r_[0, np.cumsum(nl)][:-1]; ch = af[off + b["act"]]
    adv = margin_rel(b["score_rel"], b["n"]) - np.load(crit / f"{d.name}.npy")
    rec = np.repeat(np.arange(n), nl); f = af[:, L:L + 32]; kind = b["kind"]; cf = ch[:, L:L + 32]; stay_row = f[:, 23] == 1; stayed = cf[:, 23] == 1
    def any_(mask):
        out = np.zeros(n, bool); out[np.unique(rec[mask])] = True; return out
    def stay_val(k, col):
        out = np.zeros(n, np.int32); m = (kind[rec] == k) & stay_row; out[rec[m]] = f[m, col]; return out
    att, blk = kind[rec] == 1, kind[rec] == 2
    add("free block", any_(blk & ~stay_row & (f[:, 3] > 0) & (f[:, 7] == 0)), stayed, adv, None)
    stay21 = stay_val(1, 21)
    add("free attack", any_(att & ~stay_row & (f[:, 10] == 0) & (f[:, 6] == 0) & (f[:, 0] > 1) & (f[:, 21] <= stay21[rec])), stayed, adv, None)
    lost = lambda x: (x[:, 10] > 0) & (x[:, 9] == x[:, 10]) & (x[:, 11] == 0) & (x[:, 19] == 0) & (x[:, 10] >= x[:, 12])
    add("lost attacker", any_(att & ~stay_row & (f[:, 6] == 0) & lost(f)), ~stayed & lost(cf), adv, None)
    stay16 = stay_val(2, 16)
    add("needless chump", any_(blk & ~stay_row & (f[:, 3] > 0) & (f[:, 7] == 1) & (f[:, 8] == 0)) & (stay16 >= 30), ~stayed & (cf[:, 7] == 1) & (cf[:, 8] == 0), adv, None)
    add("swing back (existing)", any_(att & ~stay_row & (f[:, 22] == 1) & (f[:, 19] == 0)) & (stay_val(1, 22) == 0), ~stayed & (cf[:, 22] == 1) & (cf[:, 19] == 0), adv, None)
print(f"{'rule':24s} {'with: n':>9s} {'mean':>8s} {'against: n':>11s} {'mean':>8s} {'with - against':>15s} {'2 s.e.':>7s}")
for k, g in G.items():
    w, a = np.concatenate(g["with"]), np.concatenate(g["against"]); se = np.sqrt(w.var() / len(w) + a.var() / len(a))
    print(f"{k:24s} {len(w):9d} {w.mean():+8.3f} {len(a):11d} {a.mean():+8.3f} {w.mean() - a.mean():+15.3f} {2 * se:7.3f}")
