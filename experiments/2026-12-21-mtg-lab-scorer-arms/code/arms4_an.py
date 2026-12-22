"""Four arms, many games each (D = the pools of A built by the pooled free-label scorer): A the final drafter's 1,152 decks, B the same with the weakest spell swapped for one more basic, C the cycle-0 drafter's decks.
1. arm contrasts (did the drafter improve after its first step; does one more land help)  2. true spread, all / same packs
3. what each scorer sees of it  4. best of K drafts of the same packs. FAKE=seed simulates games with known truth."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from ceil import sig, sigma_of, ceiling
from scorer_models import base_features, gain, auc
from scorer_free import weights_of
import warnings, collections; warnings.filterwarnings("ignore")
DP = W / "deep"; R = [json.loads(l) for l in open(DP / "pools.jsonl")]; nF = len(R); z = np.load(DP / "arms4.npz"); M = z["M"].astype(int); lands = z["lands"]; N = len(M); arm = np.arange(N) // nF; base = np.arange(N) % nF; assert N == 4 * nF
nm = np.array(NAMES); X = base_features(M, nm).astype(np.float32); B = DN / "bridge"; S = {}
for k, f in (("17Lands", DN / "human/fdn-deck-model.json"), ("s0", B / "s0.json"), ("s-c01", B / "s-c01.json"), ("last refit", B / "s-current.json")): S[k] = X @ weights_of(json.loads(Path(f).read_text()), NAMES).astype(np.float32)
S["free"] = X @ np.load(W / "s_ppo.npz")["w"].astype(np.float32); S["pooled"] = X @ weights_of(json.loads((W / "s-pooled.json").read_text()), NAMES).astype(np.float32)
vh = np.load(DP / "values.npz")["H"].mean(1)                                       # value head: only for arm A (its rows 0-1151) and C
def games(d):
    out = []
    for c in sorted((DP / d).glob("c*/done")):
        L = [x for f in read_logs(c.parent) for x in f]; a, b = pair_of(np.array([x[0] for x in L], np.uint64), N); out.append(np.column_stack([a, b, [x[2][0] for x in L]]))
    return np.concatenate(out)
pol = np.array([q["pol"] for q in R]); deal = np.array([q["deal"] for q in R]); cell_ = np.array([q["deal"] * 8 + q["seat"] for q in R]); pod_ = np.array([q["deal"] * 100 + q["rep"] + (50 if q["pol"] == "D" else 0) for q in R])
clu = np.where(arm != 2, pod_[base], 10**6 + base); cell = np.where(arm != 2, cell_[base], 10**6 + base)
rng = np.random.default_rng(0); FAKE = os.environ.get("FAKE")
if FAKE:
    f = np.random.default_rng(int(FAKE)); s = S["free"]; own = f.normal(0, .15, nF); t = .8 * (s - s[arm == 0].mean()); t[arm != 2] += np.tile(own, 3); t[arm == 1] = t[arm == 0] + f.normal(.05, .1, nF); t[arm == 2] += f.normal(0, .15, nF) - t[arm == 2].mean() + .13
    n_ = int(os.environ.get("N", 30000)); a, b = f.integers(0, N, n_), f.integers(0, N, n_); k = a != b; a, b = a[k], b[k]; y = (f.random(len(a)) < sig(t[a] - t[b])).astype(float)
    p_ = lambda i, j: np.mean([sig(t[x] - t[arm == j]).mean() for x in np.flatnonzero(arm == i)[::3]]); print("TRUTH A vs C %.4f  B vs C %.4f  B vs A %.4f  D vs A %.4f" % (p_(0, 2), p_(1, 2), p_(1, 0), p_(3, 0)))
    d1 = pol == "D1"; w_ = np.array([sig(t[j] - t).mean() for j in np.flatnonzero(arm == 0)[d1]]); u, c = np.unique(cell_[d1], return_inverse=True); mu = np.bincount(c, w_) / np.bincount(c); print("TRUTH V all %.5f same packs %.5f | r(free) all %.3f same packs %.3f" % (w_.var(), ((w_ - mu[c])**2).sum() / (len(w_) - len(u)), np.corrcoef(s[:nF][d1], w_)[0, 1], np.corrcoef(s[:nF][d1] - (np.bincount(c, s[:nF][d1]) / np.bincount(c))[c], w_ - mu[c])[0, 1]))
else:
    G = games("arms4"); print("games", len(G), "draws", int((G[:, 2] == 0).sum())); G = G[G[:, 2] != 0]; a, b, y = G[:, 0].astype(int), G[:, 1].astype(int), (G[:, 2] > 0).astype(float)
print("decided games", len(y), "| decks per policy", dict(collections.Counter(pol.tolist())), "| games per deck %.1f" % (2 * len(y) / N))
# ---- 1. arm contrasts: y = 1/2 + seat + m[group a] - m[group b], errors clustered by drafted pod on both sides
def contrast(grp, names, want):
    K = len(names); D_ = np.zeros((len(y), K + 1)); ok = (grp[a] >= 0) & (grp[b] >= 0); r_ = np.arange(len(y)); D_[r_[ok], grp[a][ok]] += 1; D_[r_[ok], grp[b][ok]] -= 1; D_[:, K] = 1; D_, yy, ca, cb = D_[ok][:, 1:], y[ok] - .5, clu[a][ok], clu[b][ok]      # group 0 is the reference
    H = np.linalg.inv(D_.T @ D_); th = H @ (D_.T @ yy); u = D_ * (yy - D_ @ th)[:, None]; uq, inv = np.unique(np.r_[ca, cb], return_inverse=True); C = np.zeros((len(uq), D_.shape[1])); np.add.at(C, inv, np.r_[u, u]); same = ca == cb; V = H @ (C.T @ C - u.T @ u) @ H; V0 = H @ (u.T @ u) @ H; out = {}
    for t, cc in want.items():
        v = np.zeros(K + 1); [v.__setitem__(names.index(k), w) for k, w in cc.items()]; v = np.r_[v[1:K], v[K]]; out[t] = (v @ th, max(v @ V @ v, v @ V0 @ v) ** .5)
    return out
wr = lambda i, j: sig(i[:, None] - j[None, ::2]).mean()
for t, (e, se) in contrast(np.array([1, 2, 0, 3])[arm], ["C", "A", "B", "D"], {"A vs C": {"A": 1, "C": -1}, "D vs A": {"D": 1, "A": -1}, "B vs A": {"B": 1, "A": -1}, "D vs C": {"D": 1, "C": -1}, "B vs C": {"B": 1, "C": -1}}).items():
    p, q = t[0], t[-1]; ix = {"A": 0, "B": 1, "C": 2, "D": 3}; print(f"{t}: real {.5+e:.4f} +-{1.96*se:.4f}   predicted " + "  ".join(f"{k} {.5+wr(s[arm==ix[p]], s[arm==ix[q]])-wr(s[arm==ix[q]], s[arm==ix[q]]):.3f}" for k, s in S.items()))
g17 = lands[base] >= 17; grp = np.where(arm == 2, 0, 1 + 2 * np.array([0, 1, 0, 2])[arm] + g17); names = ["C", "A16", "A17", "B16", "B17", "D16", "D17"]
for t, (e, se) in contrast(grp, names, {"16 lands -> 17": {"B16": 1, "A16": -1}, "17 lands -> 18": {"B17": 1, "A17": -1}, "D vs A, A had 16 lands": {"D16": 1, "A16": -1}, "D vs A, A had 17 lands": {"D17": 1, "A17": -1}, "A17 vs C": {"A17": 1, "C": -1}, "A16 vs C": {"A16": 1, "C": -1}, "B17 vs C": {"B17": 1, "C": -1}}).items(): print(f"   {t}: {100*e:+.2f} +-{196*se:.2f} points")
gp = np.where(arm == 2, 0, np.where(np.isin(arm, (1, 3)), -1, 1 + (pol[base] == "D"))); print("   by policy:", {t: f"{.5+e:.4f}+-{1.96*se:.4f}" for t, (e, se) in contrast(gp, ["C", "D1", "D"], {"A sampled vs C": {"D1": 1, "C": -1}, "A best move vs C": {"D": 1, "C": -1}}).items()})
# ---- 2. true spread of the final drafter's decks: a deck and its one-land twin share their games (each game minus its group mean)
i, o, r = np.r_[a, b], np.r_[b, a], np.r_[y, 1 - y]; seat = np.r_[np.zeros(len(a)), np.ones(len(b))].astype(int); pg = np.where(arm == 2, 8, arm * 2 + np.where(pol[base] == "D", 1, 0)); key = (pg[i] * 9 + pg[o]) * 2 + seat; m = np.bincount(key, r) / np.maximum(np.bincount(key), 1); r = r - m[key]
k = cell[i] != cell[o]; i, o, r = i[k], o[k], r[k]; bi, w = base[i], arm[i]
def tables(sel):
    j = bi[sel]; return np.bincount(j, minlength=nF).astype(float), np.bincount(j, r[sel], minlength=nF), np.bincount(j, r[sel] ** 2, minlength=nF)
T = {"A": tables(w == 0), "A+B+D": tables(w != 2), "C": tables(w == 2)}
D1 = np.flatnonzero(pol == "D1"); uc, ci = np.unique(cell_[D1], return_inverse=True); C = len(uc); ud = np.unique(deal[D1]); cd_ = np.array([deal[D1][ci == c][0] for c in range(C)]); xs = {k_: s[:nF] for k_, s in S.items()}; xs["value head"] = vh[:nF]
def comps(cw, tb, s=None):
    n, s1, s2 = tb; w_ = cw[ci]; V = (w_ * (s1[D1]**2 - s2[D1])).sum() / (w_ * n[D1] * (n[D1] - 1)).sum(); S1, N1 = np.bincount(ci, s1[D1], minlength=C), np.bincount(ci, n[D1], minlength=C)
    Vb = (cw * (S1**2 - np.bincount(ci, s1[D1]**2, minlength=C))).sum() / (cw * (N1**2 - np.bincount(ci, n[D1]**2, minlength=C))).sum(); out = [V, Vb, V - Vb]
    if s is not None:
        x = s[D1]; kc = np.bincount(ci, minlength=C); wn = w_ * n[D1]; mu = np.bincount(ci, wn * x, minlength=C) / np.maximum(np.bincount(ci, wn, minlength=C), 1e-9); xw = x - mu[ci]; vw = (w_ * (x - (np.bincount(ci, x, minlength=C) / kc)[ci])**2 * kc[ci] / (kc[ci] - 1)).sum() / w_.sum()
        bw = (w_ * xw * s1[D1]).sum() / (w_ * n[D1] * xw * x).sum(); xa = x - (wn * x).sum() / wn.sum(); va = (w_ * (x - (w_ * x).sum() / w_.sum())**2).sum() / w_.sum(); ba = (w_ * xa * s1[D1]).sum() / (wn * xa * x).sum()       # slopes of truth on s
        out += [ba * np.sqrt(va / max(V, 1e-9)), bw * np.sqrt(vw / max(V - Vb, 1e-9)), ba, bw, np.sqrt(va), np.sqrt(vw)]
    return out
def boot(f, B_=500):
    bs = [f(np.bincount(rng.integers(0, len(ud), len(ud)), minlength=len(ud)).astype(float)[np.searchsorted(ud, cd_)]) for _ in range(B_)]; return np.nanpercentile(np.array(bs), [2.5, 97.5], axis=0)
for t in ("A", "A+B+D"):
    e, q = comps(np.ones(C), T[t]), boot(lambda cw: comps(cw, T[t])); print(f"games of arm {t}, {T[t][0][D1].mean():.1f} per deck; true variance over sampled final decks: " + "; ".join(f"{u} {v:.5f} [{lo:.5f},{hi:.5f}] = sd {100*max(v,0)**.5:.1f} [{100*max(lo,0)**.5:.1f},{100*max(hi,0)**.5:.1f}] points" for u, v, lo, hi in zip(("all", "between packs/seats", "same packs"), e, *q)))
n, s1, s2 = T["C"]; V = (s1**2 - s2).sum() / (n * (n - 1)).sum(); bs = [(lambda j: (s1[j]**2 - s2[j]).sum() / (n[j] * (n[j] - 1)).sum())(rng.integers(0, nF, nF)) for _ in range(500)]; print(f"cycle-0 decks: true variance {V:.5f} [{np.percentile(bs,2.5):.5f},{np.percentile(bs,97.5):.5f}] = sd {100*max(V,0)**.5:.1f} points")
e = comps(np.ones(C), T["A+B+D"]); sg = sigma_of(max(e[0], 1e-6)); print("ceiling between two sampled final decks: gain %.4f auc %.3f acc %.3f" % ceiling(sg * 2**.5))
print("scorer        r all decks           r same packs          slope(points per point predicted) all / same packs"); Q = {}
for k_, s in xs.items():
    u = .234 if k_ != "value head" else 1; v, q = comps(np.ones(C), T["A+B+D"], s), boot(lambda cw: comps(cw, T["A+B+D"], s)); Q[k_] = v; print(f"{k_:12s} {v[3]:.2f} [{q[0][3]:.2f},{q[1][3]:.2f}]   {v[4]:.2f} [{q[0][4]:.2f},{q[1][4]:.2f}]   {v[5]/u:.2f} [{q[0][5]/u:.2f},{q[1][5]/u:.2f}] / {v[6]/u:.2f} [{q[0][6]/u:.2f},{q[1][6]/u:.2f}]   sd of its predictions {100*u*v[7]:.1f} / {100*u*v[8]:.1f} points")
# ---- 3. gain and AUC over all games, by arms
for t, k in (("games among A, B, D", (arm[a] != 2) & (arm[b] != 2)), ("C-C", (arm[a] == 2) & (arm[b] == 2)), ("all games", np.ones(len(y), bool))):
    line = f"{t} n {k.sum()}:"
    for k_, s in S.items(): d = (s[a] - s[b])[k]; sl = np.polyfit(d, y[k] - .5, 1)[0] * 4; g_ = gain(d * sl, y[k]); line += f"  {k_} {g_.mean():.4f}+-{1.96*g_.std()/len(g_)**.5:.4f} auc {auc(d, y[k]):.3f}"
    print(line)
# ---- 4. best of K drafts of the same packs, judged by real results
n, s1, _ = T["A+B+D"]; rb = s1 / np.maximum(n, 1); eK = {2: .5642, 4: 1.0294, 8: 1.4236}; sdw = max(e[2], 0) ** .5; I0 = np.full((C, 8), -1); pos = np.zeros(C, int)
for j, c in zip(D1, ci): I0[c, pos[c]] = j; pos[c] += 1
print("best of K drafts of the same packs, gain in points (perfect = e_K x true sd)")
for K in (2, 4, 8):
    line = f"  K={K}  perfect {100*eK[K]*sdw:.1f}"
    for k_, s in xs.items():
        g_ = np.mean([(lambda I: rb[I[np.arange(C), s[I].argmax(1)]] - rb[I].mean(1))(I0[:, q * K:(q + 1) * K]) for q in range(8 // K)], 0); dm = np.array([g_[cd_ == d].mean() for d in ud]); line += f" | {k_} {100*g_.mean():+.1f}+-{196*dm.std(ddof=1)/len(dm)**.5:.1f}"
    print(line)
if not FAKE: np.savez(DP / "summary.npz", V=e, **{f"r:{k_}": v for k_, v in Q.items()})
