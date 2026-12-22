# Copied verbatim from mtg/data.nosync/lab/ppo-noise/delta_sources.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Where the critic's step-to-step changes (the noise in GAE) come from:
delta_t = V(next decision of the seat) - V(this one), split by what happened
in between. Usage: delta_sources.py [critic npy dir] [chunks]"""
import sys, warnings
from pathlib import Path
import numpy as np
warnings.filterwarnings("ignore")
REPO = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(REPO / "mtg/tools"))
from ppo_noise import *  # noqa
torch.set_num_threads(2)
crit = sys.argv[1] if len(sys.argv) > 1 and sys.argv[1] != "-" else None
which = sys.argv[2] if len(sys.argv) > 2 else "0-2"
data = Path(sys.argv[3]) if len(sys.argv) > 3 else REPO / "mtg/data.nosync/lab/sp-c08"
dev = torch.device("cpu")
m = load_net(None, dev)
rows = []
AD = {l: [] for l in (0.0, 0.5, 0.8, 0.95, 1.0)}
SRC = {l: [] for l in AD}  # the same advantages, split by the source of each delta they add up
PASS = []
for d in chunk_dirs(data, which):
    b = load_iteration(d, m.spec)
    n = len(b["act"])
    real = margin_rel(b["score_rel"], b["n"])
    if crit:
        v = np.load(Path(crit) / f"{d.name}.npy")
    else:
        with torch.no_grad():
            zc = F.relu(m.dc_ln(m.dc_block(m.dc_stem(torch.from_numpy(b["obs"]).float() * m.obs_scale))))
            c = m.dc2(F.relu(m.dc1(torch.cat([zc, F.relu(m.dc_hid(torch.from_numpy(b["hid"]).float() * m.hid_scale))], 1)))).numpy()
        v = margin_rel(c, b["n"])
    order = np.lexsort((np.arange(n), b["mover"], b["game"]))
    g, mv = b["game"][order], b["mover"][order]
    same = np.r_[(g[1:] == g[:-1]) & (mv[1:] == mv[:-1]), False]
    nxt = np.r_[order[1:], 0]
    i, j = order, nxt
    delta = np.where(same, v[j] - v[i], real[i] - v[i])
    O = b["obs"].astype(np.int32)
    between = np.where(same, j - i - 1, 0)  # decisions of the opponent in between (records are in play order)
    mydraw = same & (O[j, 49] < O[i, 49])
    oppdraw = same & (O[j, 73] < O[i, 73])
    life = same & ((O[j, 48] != O[i, 48]) | (O[j, 72] != O[i, 72]))
    turn = same & (O[j, 0] != O[i, 0])
    cat = np.where(~same, 0, np.where(mydraw & oppdraw, 1, np.where(mydraw, 2, np.where(oppdraw, 3, np.where(between > 0, 4, 5)))))
    kind = b["kind"][i]
    first = np.r_[True, ~same[:-1]]
    rows.append(np.stack([delta, cat, life, between, kind, v[i], real[i], first, O[i, 0]], 1))
    for l in AD:
        AD[l].append(gae(b["game"], b["mover"], real, v, l)[0])
        # backward sums of delta x [source], per seat, in `order`'s order
        D = np.zeros((n, 6)); D[np.arange(n), cat] = delta
        S = D.copy()
        if l:
            for t in range(n - 2, -1, -1):
                if same[t]:
                    S[t] += l * S[t + 1]
        SRC[l].append(S)
    PASS.append((b["kind"][i] == 0) & (b["act"][i] == 0))
R = np.concatenate(rows)
delta, cat = R[:, 0], R[:, 1].astype(int)
names = ["end of the game (result - last value)", "both drew (a turn cycle)", "I drew, opponent did not", "opponent drew, I did not", "opponent acted, no draw", "only my own move resolved"]
tot = (delta ** 2).sum()
print(f"critic: {crit or 'run'}; decisions {len(delta)}, explained variance {1 - np.var(R[:,6] - R[:,5]) / np.var(R[:,6]):.3f}")
E = lambda s: 1 - np.var(R[s, 6] - R[s, 5]) / np.var(R[s, 6])
print("explained variance at the seat's first decision %.3f; by turn: " % E(R[:, 7] == 1) + ", ".join(f"{a}-{b}: {E((R[:, 8] >= a) & (R[:, 8] <= b)):.3f}" for a, b in ((1, 4), (5, 8), (9, 12), (13, 99))))
print("share of decisions / of sum delta^2 / mean delta^2 / mean delta")
for k, nm in enumerate(names):
    s = cat == k
    print(f"{nm:40s} {s.mean():6.3f} {(delta[s]**2).sum() / tot:6.3f} {np.mean(delta[s]**2):8.4f} {delta[s].mean():+8.4f}")
print("var of advantage:", {l: round(float(np.var(np.concatenate(a))), 4) for l, a in AD.items()}, " mean delta^2", round(tot / len(delta), 4), "per seat-game sum", round(tot / len(delta) * len(delta) / (2000 * len(rows)), 3))

print("shares of Var(advantage) by source, and by lambda (they add up to 1):")
print(f"{'':40s}" + "".join(f"{l:>8}" for l in AD))
S = {l: np.concatenate(SRC[l]) for l in AD}
for k, nm in enumerate(names):
    print(f"{nm:40s}" + "".join(f"{np.cov(S[l][:, k], S[l].sum(1))[0, 1] / np.var(S[l].sum(1)):8.3f}" for l in AD))
