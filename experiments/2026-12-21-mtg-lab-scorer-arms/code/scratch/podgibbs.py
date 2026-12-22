"""True spread of deck strength in the pod games (final play net), by a random-effects Bradley-Terry model sampled with Polya-Gamma Gibbs steps.
Swiss pairing depends only on earlier results, which are in the likelihood, so it does not bias this estimate (it does bias moment estimates).
strength of deck i = mean of its type + slope x scorer + own part; own part ~ N(0, sd_type). Decks of a pod are sampled jointly (8 x 8 blocks).
usage: podgibbs.py [SCORER|none] [ITERS] [FAKE_SEED]"""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
SC, IT, FAKE = sys.argv[1] if len(sys.argv) > 1 else "none", int(sys.argv[2]) if len(sys.argv) > 2 else 700, int(sys.argv[3]) if len(sys.argv) > 3 else 0
FN = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); XX, A, B, Y, T, F_, o = [], [], [], [], [], [], 0
for f in sorted(FN.glob("pod-*.npz")):
    q = np.load(f, allow_pickle=True); XX.append(q["X"]); A.append(q["a"] + o); B.append(q["b"] + o); Y.append(q["y"]); T += ["D" if "pick=" in str(s) else "H" for s in q["lab"]]; F_.append((f.name, len(q["X"]), len(q["a"]))); o += len(q["X"])
X, a, b, y, T = np.concatenate(XX), np.concatenate(A), np.concatenate(B), np.concatenate(Y), np.array(T); k = y != .5; a, b, y = a[k], b[k], y[k]; N = o; P = N // 8; assert (a // 8 == b // 8).all()
W = {"free": np.load(D / "s_ppo.npz")["w"], "last refit": weights_of(json.loads((REPO / "mtg/data.nosync/bridge/s-current.json").read_text()), nm), "s0": weights_of(json.loads((REPO / "mtg/data.nosync/bridge/s0.json").read_text()), nm)}
S = {n: (X @ w.astype(np.float32)).astype(float) for n, w in W.items()}; isD = T == "D"; rng = np.random.default_rng(1); sig = lambda x: 1 / (1 + np.exp(-x))
if FAKE:      # Swiss pods with known strengths: real decks and types, true own part sd .12 (D) and .25 (H), slope 1 on the free scorer, 3 rounds, one game each
    f = np.random.default_rng(FAKE); s = S["free"] + np.where(isD, f.normal(0, .12, N), f.normal(0, .25, N)); aa, bb, yy = [], [], []
    for p in range(P):
        pts = np.zeros(8)
        for rd in range(3):
            od = np.lexsort((f.random(8), -pts))
            for m in range(4):
                i, j = od[2 * m], od[2 * m + 1]; w = [0, 0]
                while max(w) < 1: u = f.random() < sig(s[8 * p + i] - s[8 * p + j]); w[0 if u else 1] += 1; aa.append(8 * p + i); bb.append(8 * p + j); yy.append(float(u))
                pts[i if w[0] == 1 else j] += 1
    a, b, y = np.array(aa), np.array(bb), np.array(yy); print("SIMULATED: true sd of the strength, D %.3f, H %.3f; own part D .12, H .25" % (s[isD].std(), s[~isD].std()))
print("files", F_, "| decks", N, "D", isD.sum(), "H", (~isD).sum(), "games", len(y), "scorer", SC)
use = SC != "none"; x = S[SC] if use else np.zeros(N); x = np.where(isD, x - x[isD].mean(), x - x[~isD].mean()); Z = np.stack([isD.astype(float)] + ([x * isD, x * ~isD] if use else []), 1); p_ = Z.shape[1]; Zp = Z.reshape(P, 8, p_)
pod, ia, ib = a // 8, a % 8, b % 8; kap = y - .5; th, sd, c, s_ = np.zeros(p_), {True: .2, False: .3}, 0., np.zeros(N); K = np.arange(1, 41) - .5; t0 = time.time(); out = []
tail = lambda z: None
def pg1(z):
    """PG(1, z), 40 terms of the gamma series plus the mean of the rest"""
    d = K[None, :]**2 + (z[:, None] / (2 * np.pi))**2; g = rng.standard_exponential(d.shape, dtype=np.float32); v = (g / d).sum(1) / (2 * np.pi**2); m = np.where(np.abs(z) < 1e-6, .25, np.tanh(z / 2) / (2 * np.where(np.abs(z) < 1e-6, 1, z))); return v + m - (1 / d).sum(1) / (2 * np.pi**2)
for it in range(IT):
    om = pg1(s_[a] - s_[b] + c); r0 = kap - om * c; Am = np.zeros((P, 8, 8)); np.add.at(Am, (pod, ia, ia), om); np.add.at(Am, (pod, ib, ib), om); np.add.at(Am, (pod, ia, ib), -om); np.add.at(Am, (pod, ib, ia), -om); r = np.zeros((P, 8)); np.add.at(r, (pod, ia), r0); np.add.at(r, (pod, ib), -r0)
    iv = np.where(isD, sd[True]**-2, sd[False]**-2).reshape(P, 8); Q = Am.copy(); Q[:, np.arange(8), np.arange(8)] += iv; AZ = Am @ Zp; sol = np.linalg.solve(Q, np.concatenate([AZ, r[..., None]], 2)); Pt = np.einsum("pij,pik->jk", Zp, AZ - Am @ sol[..., :p_]) + np.eye(p_) * 1e-4; rt = np.einsum("pij,pi->j", Zp, r - np.einsum("pij,pj->pi", Am, sol[..., p_]))
    Ct = np.linalg.inv(Pt); th = Ct @ rt + np.linalg.cholesky(Ct) @ rng.standard_normal(p_)          # type gap and slopes, strengths integrated out
    mu = (Zp @ th); L = np.linalg.cholesky(Q); m = np.linalg.solve(Q, (r + iv * mu)[..., None])[..., 0]; s_ = (m + np.linalg.solve(np.swapaxes(L, 1, 2), rng.standard_normal((P, 8, 1)))[..., 0]).reshape(N); u = s_ - Z @ th
    for t in (True, False): e = u[isD == t]; sd[t] = (.5 * (e @ e) / rng.gamma((len(e) - 1) / 2)) ** .5
    c = (kap - om * (s_[a] - s_[b])).sum() / om.sum() + rng.standard_normal() / om.sum() ** .5
    if it >= IT // 4: tot = [np.hypot(th[1 + (not t)] * x[isD == t].std(), sd[t]) if use else sd[t] for t in (True, False)]; out.append([sd[True], sd[False], th[0], c, *tot, *((th[1], th[2]) if use else (0, 0))])
o_ = np.array(out); q = lambda v: f"{np.mean(v):.3f} [{np.percentile(v,2.5):.3f},{np.percentile(v,97.5):.3f}]"
ess = lambda v: len(v) / (1 + 2 * sum(max(0, np.corrcoef(v[:-l], v[l:])[0, 1]) for l in range(1, 40)))
print(f"{IT} steps, {time.time()-t0:.0f}s; effective draws for sd D {ess(o_[:,0]):.0f}, H {ess(o_[:,1]):.0f}")
print("own part, logits: D", q(o_[:, 0]), " H", q(o_[:, 1]), "| gap D - H", q(o_[:, 2]), "| first-seat term", q(o_[:, 3])); print("total sd of true strength, logits: D", q(o_[:, 4]), " H", q(o_[:, 5]))
if use: print("slope on the scorer: D", q(o_[:, 6]), " H", q(o_[:, 7])); rD, rH = (o_[:, 6] * x[isD].std() / o_[:, 4]), (o_[:, 7] * x[~isD].std() / o_[:, 5]); print("correlation of the scorer with true strength: D", q(rD), " H", q(rH))
# the same spread as a win probability against such decks (what the report calls points)
z_ = rng.standard_normal((400, 2000)); pt = lambda v: np.array([sig(v_ * z_[:1].T - v_ * z_[1:2]).mean(1).std() for v_ in v[::20]]) * 100; print("spread in points against the same kind of deck: D", q(pt(o_[:, 4])), " H", q(pt(o_[:, 5])))
