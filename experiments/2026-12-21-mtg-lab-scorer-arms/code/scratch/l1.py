"""How much of a game's result is card luck that can be subtracted without bias?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from official import model_s
from vlib import pair_of
import warnings; warnings.filterwarnings("ignore")
LD = D / (sys.argv[1] if len(sys.argv) > 1 else "luck-c08"); M = np.load(D / "current-decks.npy"); n = len(M)
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS)
s = model_s(base_features(M, nm), nm, REPO / "mtg/data.nosync/bridge/s-current.json")[0]; H = np.load(D / "current-values.npz")["H"]
R = []
for f in sorted(LD.glob("c*.npz")):
    z = np.load(f); N = len(z["deal"]); a, b = pair_of(z["deal"], n); y = z["score"].astype(float)
    dl = np.zeros((N, 2)); np.add.at(dl, (z["dg"], z["dmv"].astype(int)), z["luck"])
    # opening hands: the first mulligan decision's value minus the mean over random hands of the same deck (same play/draw)
    op = np.zeros((N, 2)); k = np.flatnonzero(z["kind"] == 3); key = z["g"][k].astype(np.int64) * 2 + z["mv"][k]; _, fi = np.unique(key, return_index=True); k = k[fi]
    dk = np.where(z["mv"][k] == 0, a[z["g"][k]], b[z["g"][k]]); act = z["act"][k].astype(int); base = np.where(act == 1, H[dk, 0::2].mean(1), H[dk, 1::2].mean(1)); op[z["g"][k], z["mv"][k].astype(int)] = z["v"][k] - base
    R.append(np.column_stack([y, s[a] - s[b], op[:, 0] - op[:, 1], dl[:, 0] - dl[:, 1]]))
R = np.concatenate(R); R = R[R[:, 0] != 0]; y, ds, op, dr = R.T
print(len(y), "games; result variance (score units -1..1) %.4f" % y.var())
def fit(cols, yy=y):
    A = np.column_stack([np.ones(len(yy))] + cols); w = np.linalg.lstsq(A, yy, rcond=None)[0]; return w, 1 - (yy - A @ w).var() / yy.var()
for nn, cols in (("deck score S", [ds]), ("opening hands", [op]), ("draw steps", [dr]), ("hands + draws", [op, dr]), ("hands + draws + S", [op, dr, ds])):
    w, r2 = fit(cols); print(f"  {nn:20s} R2 {r2:.3f}  coefs {np.round(w[1:], 2)}")
# unbiased version with coefficient 1 (hand luck and draw luck subtracted as they are)
for nn, adj in (("y - hands", y - op), ("y - draws", y - dr), ("y - hands - draws", y - op - dr), ("y - fitted", y - fit([op, dr])[0][1] * op - fit([op, dr])[0][2] * dr)):
    c = np.corrcoef(adj, ds)[0, 1]; c0 = np.corrcoef(y, ds)[0, 1]; sl = np.polyfit(ds, adj, 1)[0]; sl0 = np.polyfit(ds, y, 1)[0]
    print(f"  {nn:20s} variance {adj.var():.3f} ({adj.var()/y.var():.2f} of the raw)   corr with S {c:.3f} (raw {c0:.3f})  slope on S {sl:.3f} (raw {sl0:.3f})  information per game x{(c/c0)**2:.2f}")
