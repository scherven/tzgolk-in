"""DeepSets correction (learned on the play run's old decks) on the final drafter's decks in real pod games. Same decks and games as g12.py."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
sys.argv = ["g6.py"]
from g6 import *
import torch, torch.nn as nn
torch.set_num_threads(2); t0 = time.time(); FN = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics"); nmz = [str(x) for x in names]
XX, A_, B_, Y_, T_ = [], [], [], [], []; o = 0
for f in sorted(FN.glob("pod-*.npz")):
    q_ = np.load(f, allow_pickle=True); XX.append(q_["X"]); A_.append(q_["a"] + o); B_.append(q_["b"] + o); Y_.append(q_["y"]); T_ += ["D" if "pick=" in str(s_) else "H" for s_ in q_["lab"]]; o += len(q_["X"])
XP, ap, bp, yp, tp = np.concatenate(XX), np.concatenate(A_), np.concatenate(B_), np.concatenate(Y_), np.array(T_); kk = yp != .5; ap, bp, yp = ap[kk], bp[kk], yp[kk]; pod = np.arange(o) // 8
nb = len(nmz) - 5; land = np.array([CARDS[c_]["land"] for c_ in nmz[:nb]]); MP = np.zeros((o, len(nmz)), np.uint8); MP[:, :nb] = XP[:, :nb]; MP[:, nb] = 15 + XP[:, -4:].argmax(1) - XP[:, :nb][:, land].sum(1)
M1 = M.copy(); M1[:, nb] = M[:, nb:].sum(1); M1[:, nb + 1:] = 0; drop = np.r_[211:218]
E0, E1 = np.delete(xf(M1, names), drop, 1), np.delete(xf(MP, names), drop, 1); keep = E0[trva].sum(0) > 30; m_, s_ = E0[trva][:, keep].mean(0), E0[trva][:, keep].std(0) + 1e-6; Z0, Z1 = ((E0[:, keep] - m_) / s_).astype(np.float32), ((E1[:, keep] - m_) / s_).astype(np.float32)
F0, F1 = M1.astype(np.float32), MP.astype(np.float32); F0[:, nb:] = 0; F1[:, nb:] = 0          # nonbasic cards only, both sides
Et = torch.from_numpy(emb); yt = torch.from_numpy((rb * 40).astype(np.float32)); wt = torch.from_numpy((n / n.mean()).astype(np.float32)); Ft, Xt, Fp, Xp = map(torch.from_numpy, (F0, Z0, F1, Z1))
class DS(nn.Module):
    def __init__(self, k=48, h=96):
        super().__init__(); self.P = nn.Linear(emb.shape[1], k, bias=False); self.V = nn.Parameter(torch.randn(F0.shape[1], k) * .1); self.phi = nn.Sequential(nn.Linear(k, k), nn.ReLU()); d = k + Xt.shape[1]
        self.net = nn.Sequential(nn.LayerNorm(d), nn.Dropout(.1), nn.Linear(d, h), nn.ReLU(), nn.Dropout(.3), nn.Linear(h, 1)); nn.init.zeros_(self.net[-1].weight)
    def forward(self, f_, x_): return self.net(torch.cat([f_ @ self.phi(self.P(Et) + self.V) / 6, x_], 1))[:, 0]
outs, outp = [], []
for sd in range(2):
    torch.manual_seed(sd); m1 = DS(); opt = torch.optim.AdamW(m1.parameters(), lr=2e-3, weight_decay=1.); T = torch.from_numpy(tr); best = (-1e9,)
    for ep in range(16):
        m1.train(); p_ = T[torch.randperm(len(T))]
        for k_ in range(0, len(p_), 512):
            j = p_[k_:k_ + 512]; loss = (wt[j] * (m1(Ft[j], Xt[j]) - yt[j]) ** 2).mean(); opt.zero_grad(); loss.backward(); opt.step()
        m1.eval()
        with torch.no_grad(): pv = m1(Ft[va], Xt[va]).numpy() / 40
        sh = max(0., (pv * rb[va]).mean() / max((pv * pv).mean(), 1e-12)); v_ = cap(sh * pv, va)[0]
        if v_ > best[0]:
            with torch.no_grad(): best = (v_, sh * m1(Ft, Xt).numpy() / 40, sh * m1(Fp, Xp).numpy() / 40, ep)
    outs.append(best[1]); outp.append(best[2]); print("seed", sd, "best epoch", best[3], "%.0fs" % (time.time() - t0), flush=True)
c0 = np.mean(outs, 0); cp = np.mean(outp, 0); report("DeepSets, unseen old decks (check: 19% before)", c0[te])
from scorer_free import weights_of
WS = {"last refit": weights_of(json.loads((REPO / "mtg/data.nosync/bridge/s-current.json").read_text()), nmz), "free": np.load(D / "s_ppo.npz")["w"], "pooled": np.load(D / "s_pooled.npz")["w"]}
def fit(d_, r_):
    c_ = 1.0
    for _ in range(20): p_ = sig(c_ * d_); c_ += (d_ * (r_ - p_)).sum() / (d_ * d_ * p_ * (1 - p_)).sum()
    return gain(c_ * d_, r_)
for p_, q_ in (("D", "D"), ("D", "H"), ("H", "H")):
    g_ = np.flatnonzero(((tp[ap] == p_) & (tp[bp] == q_)) | ((tp[ap] == q_) & (tp[bp] == p_))); u_, inv = np.unique(pod[ap[g_]], return_inverse=True); r_ = yp[g_]; line = f"{p_}-{q_} n {len(g_)}:"
    for bn, wv in WS.items():
        sb = (XP @ wv.astype(np.float32)).astype(float); ref = fit(sb[ap[g_]] - sb[bp[g_]], r_); v_ = sb + cp / .234; e_ = fit(v_[ap[g_]] - v_[bp[g_]], r_) - ref; mm = np.bincount(inv, e_ - e_.mean()); line += f"  {bn} {ref.mean():.4f}, + DeepSets {e_.mean():+.5f}+-{1.96*(mm**2).sum()**.5/len(e_):.5f}"
    print(line)
print("%.0fs" % (time.time() - t0))
