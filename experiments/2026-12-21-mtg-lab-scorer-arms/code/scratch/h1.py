"""Pool the free labels (play-training games on the old decks) with the run's own scorer for the trained drafter's decks."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
from vlib import pair_of
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); names = z["names"]; who, batch, src = z["who"], z["batch"], z["src"]; GL = z["games"]; GL = GL[GL[:, 2] != 1]
nm = [str(x) for x in names]
def wvec(path):
    mm = json.loads(Path(path).read_text())["model"]; by = {g["feature"]: g["w"] for g in mm.get("shape", [])}
    w = [mm["weights"].get(n, 0.0) for n in nm if n not in BASICS] + [mm["colors"].get(str(k), 0.0) for k in range(6)]
    for f, u in SHAPE: w += by.get(f, [0.0] * (len(u) + 1))
    return np.array(w)
B = REPO / "mtg/data.nosync/bridge"; wc = wvec(B / "s-current.json"); q = np.load(D / "s_ppo.npz"); wf = q["w"]
# Hessians: free labels (all 1.0M training games) and the 153k games behind s-current (decks of cycles 7-8, 3 of 4 batches, 12 of 16)
g = np.load(D / "ppo-games.npz"); Xf = bf(np.load(D / "decks0.npy"), names); k = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0))
def hess(X, a, b, w, n_eff):
    x = X[a] - X[b]; p = sig(x @ w.astype(np.float32)); v = (p * (1 - p)).astype(np.float32); return ((x * v[:, None]).T @ x).astype(float) * n_eff / len(a)
rng = np.random.default_rng(0); j = rng.choice(k, 150000, replace=False); Hf = hess(Xf, g["a"][j], g["b"][j], wf, 1006849)
Mc = np.load(D / "current-decks.npy"); Xc = bf(Mc, names); bb = np.arange(len(Mc)) // 3200; fb = [t for t in range(16) if t % 4 != 3]
a = np.concatenate([rng.integers(0, 3200, 12800) + 3200 * t for t in fb]); b = np.concatenate([rng.integers(0, 3200, 12800) + 3200 * t for t in fb]); Hc = hess(Xc, a, b, wc, 153497)   # distinct games
use = np.flatnonzero(src == 2); X2 = bf(z["deck"][use], names); inv = np.full(len(src), -1); inv[use] = np.arange(len(use)); ds = DeckStats(GL, who, batch, len(src))
def ev(w, nme, ref=None):
    s = np.full(len(src), np.nan); s[use] = X2 @ w.astype(np.float32); out = []
    for t, tn in ((3, "D-D"), (2, "P1-P1")):
        G = GL[(src[GL[:, 0]] == 2) & (who[GL[:, 0]] == t) & (who[GL[:, 1]] == t)]; d = s[G[:, 0]] - s[G[:, 1]]; y = G[:, 2] / 2.; sl = np.polyfit(d, y - .5, 1)[0] * 4; qg = gain(d * sl, y); e, ci = ncorr(ds, s, (src == 2) & (who == t), batch * 8 + who, B=200)
        dif = "" if ref is None else " (vs s-current %+.4f+-%.4f)" % ((qg - ref[tn]).mean(), 1.96 * (qg - ref[tn]).std() / len(y) ** .5); out.append((f"{tn}: gain {qg.mean():.4f}{dif} auc {auc(d, y):.4f} r {e[0]:.3f} [{ci[0,0]:.2f},{ci[1,0]:.2f}]", qg))
    print(f"{nme:44s} " + "  ".join(o[0] for o in out), flush=True); return {"D-D": out[0][1], "P1-P1": out[1][1]}
ref = ev(wc, "s-current (run's scorer, 153k D-era games)"); ev(wf, "free labels only (old decks)", ref); I = np.eye(len(wf)) / 0.1
for al in (.003, .01, .03, .1, .3, 1.0):
    w = np.linalg.solve(al * Hf + Hc + I, al * Hf @ wf + (Hc + I) @ wc); ev(w, f"pooled, free labels at weight {al}", ref)
    if al == .1: np.savez(D / "s_pooled.npz", w=w)
# add the 20,000 sp-c08 games (current decks, final play net)
v = np.load(D / "vals-c08.npz"); aa, bb_ = pair_of(v["deal"], len(Mc)); y = v["score"]; kk = y != 0; aa, bb_, y = aa[kk], bb_[kk], (y[kk] > 0).astype(float)
al = .1; w0 = np.linalg.solve(al * Hf + Hc + I, al * Hf @ wf + (Hc + I) @ wc); P = al * Hf + Hc + I; th = w0.copy(); x = (Xc[aa] - Xc[bb_]).astype(np.float32)
for _ in range(6):
    p = sig(x @ th.astype(np.float32)).astype(float); th -= np.linalg.solve(P + ((x * (p * (1 - p)).astype(np.float32)[:, None]).T @ x), P @ (th - w0) + x.T @ (p - y).astype(np.float32))
ev(th, "pooled 0.1 + 20k T=1 games on the D-era decks", ref); np.savez(D / "s_pooled2.npz", w=th)
