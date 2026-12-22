"""Second test of the cheap corrections: learned on the play run's old decks, scored on the final drafter's decks in real pod games."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
sys.argv = ["g6.py"]
from g6 import *
from ceil import sig
t0 = time.time(); FN = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); nmz = [str(x) for x in names]
XX, A_, B_, Y_, T_ = [], [], [], [], []; o = 0
for f in sorted(FN.glob("pod-*.npz")):
    q_ = np.load(f, allow_pickle=True); XX.append(q_["X"]); A_.append(q_["a"] + o); B_.append(q_["b"] + o); Y_.append(q_["y"]); T_ += ["D" if "pick=" in str(s_) else "H" for s_ in q_["lab"]]; o += len(q_["X"])
XP, ap, bp, yp, tp = np.concatenate(XX), np.concatenate(A_), np.concatenate(B_), np.concatenate(Y_), np.array(T_); kk = yp != .5; ap, bp, yp = ap[kk], bp[kk], yp[kk]
nb = len(nmz) - 5; land = np.array([CARDS[c_]["land"] for c_ in nmz[:nb]]); MP = np.zeros((o, len(nmz)), np.uint8); MP[:, :nb] = XP[:, :nb]
lands = 15 + XP[:, -4:].argmax(1); MP[:, nb] = lands - XP[:, :nb][:, land].sum(1); print("lands per deck", np.bincount(lands), "cards", MP.sum(1).min(), MP.sum(1).max())
M1 = M.copy(); M1[:, nb] = M[:, nb:].sum(1); M1[:, nb + 1:] = 0          # basics pooled in one column, on both sides
drop = np.r_[211:218]; E0, E1 = np.delete(xf(M1, names), drop, 1), np.delete(xf(MP, names), drop, 1); keep = E0[trva].sum(0) > 30; E0, E1 = E0[:, keep], E1[:, keep]; m_, s_ = E0[trva].mean(0), E0[trva].std(0) + 1e-6; Z0, Z1 = ((E0 - m_) / s_).astype(np.float32), ((E1 - m_) / s_).astype(np.float32)
al = np.arange(N); w = np.linalg.solve(Z0.T @ Z0 + 1e4 * np.eye(Z0.shape[1]), Z0.T @ rb.astype(np.float32)); C = {"bins": Z1 @ w}
# all pairs, kernel ridge on 15,000 decks
sdF = np.sqrt(F[trva].var(0) + .02); c0_, c1_ = ((F - mu) / sdF).astype(np.float32)[:, :nb], ((MP.astype(np.float32) - mu) / sdF).astype(np.float32)[:, :nb]; ia = np.random.default_rng(3).permutation(N)[:12000]
K = (c0_[ia] @ c0_[ia].T / nb) ** 2; tt = float(np.trace(K)) / len(ia); K[np.diag_indices(len(K))] += 10 * tt; alp = cho_solve(cho_factor(K, overwrite_a=True, check_finite=False), rb[ia].astype(np.float32), check_finite=False); C["pairs"] = np.concatenate([((c1_[j_:j_ + 4000] @ c0_[ia].T / nb) ** 2) @ alp for j_ in range(0, o, 4000)]); C["bins+pairs"] = .7 * (C["bins"] + C["pairs"]); print("fitted %.0fs" % (time.time() - t0))
from scorer_free import weights_of
WS = {"last refit": weights_of(json.loads((REPO / "mtg/data.nosync/bridge/s-current.json").read_text()), nmz), "free": np.load(D / "s_ppo.npz")["w"], "pooled": np.load(D / "s_pooled.npz")["w"]}; pod = np.arange(o) // 8
def fit(d_, r_):
    c_ = 1.0
    for _ in range(20): p_ = sig(c_ * d_); c_ += (d_ * (r_ - p_)).sum() / (d_ * d_ * p_ * (1 - p_)).sum()
    return gain(c_ * d_, r_)
for p_, q_ in (("D", "D"), ("D", "H"), ("H", "H")):
    g_ = np.flatnonzero(((tp[ap] == p_) & (tp[bp] == q_)) | ((tp[ap] == q_) & (tp[bp] == p_))); u_, inv = np.unique(pod[ap[g_]], return_inverse=True); r_ = yp[g_]
    for bn, wv in WS.items():
        sb = (XP @ wv.astype(np.float32)).astype(float); ref = fit(sb[ap[g_]] - sb[bp[g_]], r_); line = f"{p_}-{q_} n {len(g_)} {bn:11s} {ref.mean():.4f}"
        for cn, cv in C.items(): v_ = sb + cv / .234; qq = fit(v_[ap[g_]] - v_[bp[g_]], r_) - ref; mm = np.bincount(inv, qq - qq.mean()); line += f" | + {cn} {qq.mean():+.5f}+-{1.96*(mm**2).sum()**.5/len(qq):.5f}"
        print(line)
