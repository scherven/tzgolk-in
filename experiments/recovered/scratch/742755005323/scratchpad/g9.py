"""Final table for the richer scorers: corrections learned on the play run's games, tested on unseen decks and on the label sets."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
sys.argv = ["g6.py"]
from g6 import *
import torch, torch.nn as nn
torch.set_num_threads(2)
t0 = time.time()
# extra deck sets: labelled decks of c00 and c01
use = np.flatnonzero(z["src"] >= 1); ML = z["deck"][use].astype(np.float32)
keepx = XE[trva].sum(0) > 30; XEt = XE[:, keepx]; mx, sx = XEt[trva].mean(0), XEt[trva].std(0) + 1e-6
ext = lambda M_: ((xf(M_, names)[:, keepx] - mx) / sx).astype(np.float32)
sdF = np.sqrt(F[trva].var(0) + .02); cen = lambda M_: ((M_ - mu) / sdF).astype(np.float32)
EL, CL = ext(ML), cen(ML)
P, PL = {}, {}      # correction to the win probability: decks0 / label decks
# 1. bins
A = Zext[trva].T @ Zext[trva]; w = np.linalg.solve(A + 1e4 * np.eye(len(A)), Zext[trva].T @ rb[trva]); P["+ curve / land / colour bins"], PL["+ curve / land / colour bins"] = Zext @ w, EL @ w
# 2. all pairs (kernel ridge)
def krr_fit(ia, lam=10):
    K = (Zc[ia] @ Zc[ia].T / Zc.shape[1]) ** 2; t = float(np.trace(K)) / len(ia); K[np.diag_indices(len(K))] += lam * t
    al = cho_solve(cho_factor(K, overwrite_a=True, check_finite=False), rb[ia].astype(np.float32), check_finite=False); return lambda Q: np.concatenate([((Q[k_:k_ + 4000] @ Zc[ia].T / Zc.shape[1]) ** 2) @ al for k_ in range(0, len(Q), 4000)])
print("learning curve, all pairs:", end=" ")
for n_ in (3750, 7500, 15000):
    f = krr_fit(trva[:n_]); c = cap(f(Zc[te]), te); print(f"{n_*105/2/1e6:.2f}M games {c[0]/Vte:.1%} (+-{c[1]/Vte:.1%});", end=" ", flush=True)
print("%.0fs" % (time.time() - t0)); P["+ all card pairs"], PL["+ all card pairs"] = f(Zc), f(CL)
# 3. DeepSets, 3 seeds
Et = torch.from_numpy(emb); yt = torch.from_numpy((rb * 40).astype(np.float32)); wt = torch.from_numpy((n / n.mean()).astype(np.float32)); Ft, Xt = torch.from_numpy(F), torch.from_numpy(Zext); FL, XLt = torch.from_numpy(ML), torch.from_numpy(EL)
class DS(nn.Module):
    def __init__(self, k=48, h=96):
        super().__init__(); self.P = nn.Linear(emb.shape[1], k, bias=False); self.V = nn.Parameter(torch.randn(F.shape[1], k) * .1); self.phi = nn.Sequential(nn.Linear(k, k), nn.ReLU()); d = k + Xt.shape[1]
        self.net = nn.Sequential(nn.LayerNorm(d), nn.Dropout(.1), nn.Linear(d, h), nn.ReLU(), nn.Dropout(.3), nn.Linear(h, 1)); nn.init.zeros_(self.net[-1].weight)
    def forward(self, f_, x_): return self.net(torch.cat([f_ @ self.phi(self.P(Et) + self.V) / 6, x_], 1))[:, 0]
outs, outl = [], []
for sd in range(3):
    torch.manual_seed(sd); m_ = DS(); opt = torch.optim.AdamW(m_.parameters(), lr=2e-3, weight_decay=1.); T = torch.from_numpy(tr); best = (-1e9,)
    for ep in range(25):
        m_.train(); p_ = T[torch.randperm(len(T))]
        for k_ in range(0, len(p_), 512):
            j = p_[k_:k_ + 512]; loss = (wt[j] * (m_(Ft[j], Xt[j]) - yt[j]) ** 2).mean(); opt.zero_grad(); loss.backward(); opt.step()
        m_.eval()
        with torch.no_grad(): pv = m_(Ft[va], Xt[va]).numpy() / 40
        sh = max(0., (pv * rb[va]).mean() / max((pv * pv).mean(), 1e-12)); v_ = cap(sh * pv, va)[0]
        if v_ > best[0]:
            with torch.no_grad(): best = (v_, sh * m_(Ft, Xt).numpy() / 40, sh * m_(FL, XLt).numpy() / 40)
    outs.append(best[1]); outl.append(best[2])
P["+ DeepSets on card vectors"], PL["+ DeepSets on card vectors"] = np.mean(outs, 0), np.mean(outl, 0)
P["+ pairs and DeepSets"] = .6 * (P["+ all card pairs"] + P["+ DeepSets on card vectors"]); PL["+ pairs and DeepSets"] = .6 * (PL["+ all card pairs"] + PL["+ DeepSets on card vectors"]); print("trained %.0fs" % (time.time() - t0))
np.savez(D / "corrections.npz", use=use, **{"L:" + k_: v_ for k_, v_ in PL.items()}, **{"P:" + k_: v_ for k_, v_ in P.items()})
# game-level table on unseen decks (both decks in the test fold) and deck-level noise-corrected r
ba, bb_ = a[(fold[a] == 4) & (fold[b] == 4)], b[(fold[a] == 4) & (fold[b] == 4)]; yy = y[(fold[a] == 4) & (fold[b] == 4)]; c0 = float(q["c"])
r0 = np.r_[y - .5, .5 - y]; rawm = np.bincount(i, r0, minlength=N) / n; Vraw = rawm[te].var() - (.25 / n[te]).mean(); g0 = None
for nm_, dp in [("additive", np.zeros(N))] + list(P.items()):
    s_ = s + dp / .234; d_ = s_[ba] - s_[bb_] + c0; gq = gain(d_, yy); g0 = gq if g0 is None else g0; cp = cap(dp, te)[0] / Vte
    rr = np.cov(s_[te], rawm[te])[0, 1] / (s_[te].std() * Vraw ** .5)
    print(f"{nm_:32s} gain {gq.mean():.4f}+-{1.96*gq.std()/len(gq)**.5:.4f} (vs additive {(gq-g0).mean():+.5f}+-{1.96*(gq-g0).std()/len(gq)**.5:.5f}) auc {auc(d_, yy):.4f}  r with true strength {rr:.3f}  captures {cp:.0%} of what additive misses")
