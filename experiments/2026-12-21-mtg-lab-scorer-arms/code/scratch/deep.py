"""The final drafter's decks with many games each: head-to-head with the cycle-0 drafter, true spread (all / same packs),
what each scorer sees of it, best of K, and the information in each kind of draft reward."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from ceil import sig, sigma_of, ceiling
from scorer_models import base_features, ext_features, gain, auc
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
DP = W / "deep"; R = [json.loads(l) for l in open(DP / "pools.jsonl")]; nF = len(R)
M = np.concatenate([decks_matrix(DP / "decks.jsonl"), np.load(W / "labels.npz")["deck"][np.load(DP / "mix-c01-rows.npy")]]); N = len(M)
def games(d, n):
    out = []
    for c in sorted((DP / d).glob("c*/done")):
        L = [x for f in read_logs(c.parent) for x in f]; a, b = pair_of(np.array([x[0] for x in L], np.uint64), n); out.append(np.column_stack([a, b, [x[2][0] for x in L]]))
    return np.concatenate(out) if out else np.zeros((0, 3))
FAKE = os.environ.get("FAKE")
if not FAKE:
    G1, G2 = games("games", nF), games("mixgames", N); G = np.concatenate([G1, G2]); G = G[G[:, 2] != 0]; a, b, y = G[:, 0].astype(int), G[:, 1].astype(int), (G[:, 2] > 0).astype(float)
pol = np.array([q["pol"] for q in R] + ["old"] * (N - nF)); cell = np.array([q["deal"] * 8 + q["seat"] for q in R] + list(range(10**6, 10**6 + N - nF))); pod = np.array([q["deal"] * 100 + q["rep"] + (50 if q["pol"] == "D" else 0) for q in R] + list(range(10**6, 10**6 + N - nF)))
nm = np.array(NAMES); X = base_features(M, nm).astype(np.float32); B = DN / "bridge"; S = {}
for k, f in (("17Lands", DN / "human/fdn-deck-model.json"), ("s0", B / "s0.json"), ("s-c01", B / "s-c01.json"), ("last refit", B / "s-current.json")): S[k] = X @ weights_of(json.loads(Path(f).read_text()), NAMES).astype(np.float32)
S["free labels"] = X @ np.load(W / "s_ppo.npz")["w"].astype(np.float32); S["pooled"] = X @ np.load(W / "s_pooled.npz")["w"].astype(np.float32)
fv = DP / "values.npz"
if not fv.exists():
    from v1 import deck_values, obs_templates
    spec = json.loads((LAB / "sp-c08/spec.json").read_text()); m = load_net(DN / "runs/bridge-play/nets/i01960.safetensors", spec); o0, mo = obs_templates(); V0, H = deck_values(m, M, 32, 0, o0, mo); np.savez(fv, H=H)
S["value head"] = np.load(fv)["H"].mean(1)
rng = np.random.default_rng(0)
if FAKE:   # simulated games with known strengths: truth = 0.8 x free-label scorer + noise inside the cell, final decks 3 points weaker
    frng = np.random.default_rng(int(FAKE)); tru = .8 * (S["free labels"] - S["free labels"].mean()) + frng.normal(0, .15, N); tru[nF:] += tru[:nF].mean() - tru[nF:].mean() + .13; n1, n2 = 10000, 15000
    a = np.r_[frng.integers(0, nF, n1), frng.integers(0, N, n2)]; b = np.r_[frng.integers(0, nF, n1), frng.integers(0, N, n2)]; k_ = a != b; a, b = a[k_], b[k_]; y = (frng.random(len(a)) < sig(tru[a] - tru[b])).astype(float); G1, G2, G = a[:n1], a[n1:], a
    f_ = np.array([sig(tru[j] - tru[:nF]).mean() for j in range(nF)]); d1 = np.flatnonzero(pol == "D1"); u_, ci_ = np.unique(cell[d1], return_inverse=True); m_ = np.bincount(ci_, f_[d1]) / np.bincount(ci_); vw = ((f_[d1] - m_[ci_])**2).sum() / (len(d1) - len(u_)); sf = S["free labels"][d1]; ms = np.bincount(ci_, sf) / np.bincount(ci_)
    print("TRUTH: V all %.5f same packs %.5f; r(free) all %.3f same packs %.3f; final win rate vs old %.4f" % (f_[d1].var(), vw, np.corrcoef(sf, f_[d1])[0, 1], np.corrcoef(sf - ms[ci_], f_[d1] - m_[ci_])[0, 1], np.mean([sig(tru[j] - tru[nF:]).mean() for j in range(nF)])))
print("games", len(G1), len(G2), "decided", len(G))
# ---- 1. head to head
fin = np.arange(N) < nF; k = fin[a] != fin[b]
if k.sum() > 100:
    F, O = np.where(fin[a], a, b)[k], np.where(fin[a], b, a)[k]; w = np.where(fin[a], y, 1 - y)[k]
    def boot(sel):
        """mean and 95% interval with two-way clusters (pods of the final decks, old decks): cluster + cluster - plain variance"""
        f, o_, ww = pod[F[sel]], O[sel], w[sel]; e_ = ww - ww.mean(); n_ = len(ww)
        def cl(g_): _, j = np.unique(g_, return_inverse=True); q_ = np.bincount(j, e_); return (q_**2).sum() / n_**2
        se = max(cl(f) + cl(o_) - (e_**2).sum() / n_**2, (e_**2).sum() / n_**2) ** .5; return ww.mean(), (ww.mean() - 1.96 * se, ww.mean() + 1.96 * se), n_
    for t, sel in (("all final decks", np.ones(len(w), bool)), ("sampled (T=1)", pol[F] == "D1"), ("best move", pol[F] == "D")):
        r = boot(sel); print(f"final vs cycle-0 decks, {t}: real {r[0]:.4f} [{r[1][0]:.4f},{r[1][1]:.4f}] n {r[2]};  predicted " + ", ".join(f"{n} {sig(s[F[sel]] - s[O[sel]]).mean():.3f}" for n, s in S.items() if n != "value head"))
# ---- 2. true spread among the final drafter's decks
def resid():
    """residual per deck-game: result minus the mean of its group (deck group x opponent group x seat)"""
    i = np.r_[a, b]; o = np.r_[b, a]; r = np.r_[y, 1 - y]; seat = np.r_[np.zeros(len(a)), np.ones(len(b))].astype(int); gp = {"D1": 0, "D": 1, "old": 2}; g_ = np.array([gp[p] for p in pol]); key = (g_[i] * 3 + (g_[o] == 2) * 1) * 2 + seat; m = np.bincount(key, r) / np.maximum(np.bincount(key), 1); return i, o, r - m[key]
i, o, r = resid(); same = cell[i] == cell[o]; i, o, r = i[~same], o[~same], r[~same]; n = np.bincount(i, minlength=N).astype(float); s1 = np.bincount(i, r, minlength=N); s2 = np.bincount(i, r * r, minlength=N)
D1 = np.flatnonzero(pol == "D1"); uc, ci = np.unique(cell[D1], return_inverse=True); C = len(uc)
def comps(cw, s=None):
    """variance components with cell weights cw (bootstrap over packs): total, between cells, within; with s: slope and r"""
    w_ = cw[ci]; num = (w_ * (s1[D1]**2 - s2[D1])).sum(); den = (w_ * n[D1] * (n[D1] - 1)).sum(); V = num / den
    S1, N1 = np.bincount(ci, s1[D1], minlength=C), np.bincount(ci, n[D1], minlength=C); cr = (cw * (S1**2 - np.bincount(ci, s1[D1]**2, minlength=C))).sum(); cd = (cw * (N1**2 - np.bincount(ci, n[D1]**2, minlength=C))).sum(); Vb = cr / cd; out = [V, Vb, V - Vb]
    if s is not None:
        x = s[D1]; mu = np.bincount(ci, x, minlength=C) / np.bincount(ci, minlength=C); xw = x - mu[ci]; wn = w_ * n[D1]; k_ = np.bincount(ci, minlength=C)[ci]; vw = (w_ * xw**2 * k_ / (k_ - 1)).sum() / w_.sum(); cw_ = (w_ * xw * s1[D1] / n[D1] * k_ / (k_ - 1)).sum() / w_.sum()
        xa = x - (w_ * x).sum() / w_.sum(); va = (w_ * xa**2).sum() / w_.sum(); ca = (w_ * xa * s1[D1] / n[D1]).sum() / w_.sum(); out += [ca / np.sqrt(va * max(V, 1e-9)), cw_ / np.sqrt(vw * max(V - Vb, 1e-9)), cw_ / vw, np.sqrt(vw), np.sqrt(va)]
    return out
deal_of = np.array([R[j]["deal"] for j in D1]); ud = np.unique(deal_of); cd_ = np.array([deal_of[ci == c][0] for c in range(C)])
def bootc(f, B_=400):
    bs = []
    for _ in range(B_): dw = np.bincount(rng.integers(0, len(ud), len(ud)), minlength=len(ud)).astype(float); bs.append(f(dw[np.searchsorted(ud, cd_)]))
    return np.nanpercentile(np.array(bs), [2.5, 97.5], axis=0)
e = comps(np.ones(C)); c_ = bootc(comps); print("games per final deck %.1f" % n[:nF].mean())
for t, v, lo, hi in zip(("all sampled final decks", "between seats/packs", "same seat and packs"), e, c_[0], c_[1]): print(f"true variance, {t:26s} {v:.5f} [{lo:.5f},{hi:.5f}]  sd {max(v,0)**.5*100:.1f} [{max(lo,0)**.5*100:.1f},{max(hi,0)**.5*100:.1f}] points")
sg = sigma_of(max(e[0], 1e-6)); print("ceiling between two such decks: gain %.4f auc %.3f acc %.3f" % ceiling(sg * 2**.5))
print("scorer          r all decks            r same packs           slope same packs   sd of prediction (points) all/same")
Q = {}
for k_, s in S.items():
    v = comps(np.ones(C), s); q = bootc(lambda cw: comps(cw, s)); Q[k_] = v; print(f"{k_:14s} {v[3]:.3f} [{q[0][3]:.2f},{q[1][3]:.2f}]    {v[4]:.3f} [{q[0][4]:.2f},{q[1][4]:.2f}]    {v[5]:.3f} [{q[0][5]:.3f},{q[1][5]:.3f}]   {v[7]*23.4:.1f}/{v[6]*23.4:.1f}")
# ---- 3. games among final decks: gain / auc
k = fin[a] & fin[b] & (cell[a] != cell[b]); yy = y[k]
for k_, s in S.items():
    d = (s[a] - s[b])[k]; sl = np.polyfit(d, yy - .5, 1)[0] * 4; q = gain(d * sl, yy); print(f"games among final decks: {k_:14s} gain {q.mean():.4f}+-{1.96*q.std()/len(q)**.5:.4f} auc {auc(d, yy):.4f} slope {sl:.2f} n {len(q)}")
# ---- 4. best of K inside a cell (real results of the picked decks)
rb = s1 / np.maximum(n, 1); eK = {2: .5642, 4: 1.0294, 8: 1.4236}; sdw = max(e[2], 0) ** .5; T = np.full((C, 8), -1); pos = np.zeros(C, int)
for j, c in zip(D1, ci): T[c, pos[c]] = j; pos[c] += 1
print("best of K drafts of the same packs, gain in points: perfect = e_K x true sd")
for K in (2, 4, 8):
    line = f"  K={K}  perfect {100*eK[K]*sdw:.1f}"
    for k_, s in S.items():
        gs = []
        for blk in range(8 // K): I = T[:, blk * K:(blk + 1) * K]; pick = I[np.arange(C), s[I].argmax(1)]; gs.append(rb[pick] - rb[I].mean(1))
        g_ = np.mean(gs, 0); dm = np.array([g_[cd_ == d].mean() for d in ud]); line += f" | {k_} {100*g_.mean():+.1f}+-{196*dm.std(ddof=1)/len(dm)**.5:.1f}"
    print(line)
np.savez(DP / "summary.npz", V=e, **{f"r:{k_}": v for k_, v in Q.items()})
