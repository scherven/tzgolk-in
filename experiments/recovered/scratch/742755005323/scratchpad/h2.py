"""How much of each scorer's error on the trained drafter's decks is estimation noise (too few games) and how much is structural?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); names = z["names"]; who, batch, src = z["who"], z["batch"], z["src"]; GL = z["games"]
nm = [str(x) for x in names]


def wvec(path):
    mm = json.loads(Path(path).read_text())["model"]; by = {g["feature"]: g["w"] for g in mm.get("shape", [])}
    w = [mm["weights"].get(n, 0.0) for n in nm if n not in BASICS] + [mm["colors"].get(str(k), 0.0) for k in range(6)]
    for f, u in SHAPE:
        w += by.get(f, [0.0] * (len(u) + 1))
    return np.array(w)


wc = wvec(REPO / "mtg/data.nosync/bridge/s-current.json"); wf = np.load(D / "s_ppo.npz")["w"]
Mc = np.load(D / "current-decks.npy"); Xc = bf(Mc, names); rng = np.random.default_rng(0)


def hess(X, a, b, w, n_eff):
    x = X[a] - X[b]; p = sig(x @ w.astype(np.float32)); v = (p * (1 - p)).astype(np.float32)
    return ((x * v[:, None]).T @ x).astype(float) * n_eff / len(a)


fb = [t for t in range(16) if t % 4 != 3]
a = np.concatenate([rng.integers(0, 3200, 12800) + 3200 * t for t in fb]); b = np.concatenate([rng.integers(0, 3200, 12800) + 3200 * t for t in fb])
Hc = hess(Xc, a, b, wc, 153497); I = np.eye(len(wc)) / 0.1
g = np.load(D / "ppo-games.npz"); Xf = bf(np.load(D / "decks0.npy"), names)
k = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)); j = rng.choice(k, 150000, replace=False); Hf = hess(Xf, g["a"][j], g["b"][j], wf, 1006849)
kd = np.flatnonzero((src == 2) & (who == 3)); Xd = bf(z["deck"][kd], names).astype(np.float64)
u, inv = np.unique(batch[kd], return_inverse=True); mu = np.stack([Xd[inv == t].mean(0) for t in range(len(u))]); Xd -= mu[inv]
# Ridge fit: sampling covariance (H + I)^-1 H (H + I)^-1.
A = np.linalg.inv(Hc + I); Sig_c = A @ Hc @ A
Ef = np.linalg.inv(Hf + I)
for nme, S_, w in (("s-current (153k D-era games)", Sig_c, wc), ("free labels (1.0M games, old decks)", Ef, wf)):
    v = np.einsum("ij,jk,ik->i", Xd, S_, Xd).mean(); vs = (Xd @ w).var()
    print(f"{nme:42s} sd of S on D decks {vs**.5:.3f} logits; estimation error sd {v**.5:.3f} logits = {v**.5*.234:.4f} in win probability; variance {v*.234**2:.5f}")
ds = DeckStats(GL, who, batch, len(src)); of = np.load(D / "s_official.npz"); use = np.flatnonzero(src == 2); X2 = bf(z["deck"][use], names)
S = {"17L": of["17L"], "s0": of["s0"], "s-c01": of["s-c01"], "s-current": of["s-current(c09)"]}
for n_, w in (("free", wf), ("pooled", np.load(D / "s_pooled.npz")["w"])):
    s = np.full(len(src), np.nan); s[use] = X2 @ w.astype(np.float32); S[n_] = s
k = (src == 2) & (who == 3)
V, se = ratio(ds.num[k], ds.den[k], ds.grp[k]); print("V on D decks %.5f+-%.5f" % (V, 1.96 * se))
for n_, s in S.items():
    e, ci = ncorr(ds, s, k, batch * 8 + who, B=600)
    print(f"{n_:10s} r {e[0]:.3f} [{ci[0,0]:.3f},{ci[1,0]:.3f}]  share of variance {e[0]**2:.2f} [{ci[0,0]**2:.2f},{min(ci[1,0],1)**2:.2f}]  V left {V*(1-e[0]**2):.5f} (sd {max(V*(1-e[0]**2),0)**.5:.3f})")
