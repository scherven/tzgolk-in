"""Small DeepSets net / factorisation machine on the additive scorer's per-deck residuals (30,000 decks, 105 games each), held out by deck."""
import sys, io, contextlib; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
sys.argv = ["g6.py"]
from g6 import *
import torch, torch.nn as nn, time
torch.set_num_threads(2)
Ft, Xt, Et = torch.from_numpy(F), torch.from_numpy(np.concatenate([Zext], 1)), torch.from_numpy(emb)
yt = torch.from_numpy((rb * 40).astype(np.float32))        # scaled so that targets are of order 1
wt = torch.from_numpy((n / n.mean()).astype(np.float32))


class DS(nn.Module):
    def __init__(self, k=48, h=96, free=True, ext=True, drop=.3):
        super().__init__()
        self.P = nn.Linear(emb.shape[1], k, bias=False); self.V = nn.Parameter(torch.randn(F.shape[1], k) * .1) if free else None; self.ext = ext
        self.phi = nn.Sequential(nn.Linear(k, k), nn.ReLU())
        d = k + (Xt.shape[1] if ext else 0)
        self.net = nn.Sequential(nn.LayerNorm(d), nn.Dropout(.1), nn.Linear(d, h), nn.ReLU(), nn.Dropout(drop), nn.Linear(h, 1))
        nn.init.zeros_(self.net[-1].weight)

    def forward(self, i):
        c = self.P(Et) + (self.V if self.V is not None else 0); z_ = Ft[i] @ self.phi(c) / 6
        return self.net(torch.cat([z_, Xt[i]], 1) if self.ext else z_)[:, 0]


class FM(nn.Module):
    def __init__(self, k=8):
        super().__init__(); self.V = nn.Parameter(torch.randn(F.shape[1], k) * .05); self.b = nn.Parameter(torch.zeros(1)); self.l = nn.Parameter(torch.zeros(F.shape[1]))

    def forward(self, i):
        x = Ft[i]; q_ = x @ self.V; return .5 * (q_ * q_ - (x * x) @ (self.V * self.V)).sum(1) + x @ self.l + self.b


def train(make, wd, seed, ep=60, lr=2e-3):
    torch.manual_seed(seed); m_ = make(); opt = torch.optim.AdamW(m_.parameters(), lr=lr, weight_decay=wd); T = torch.from_numpy(tr); best = (-1e9, None, 0)
    for e_ in range(ep):
        m_.train(); p = T[torch.randperm(len(T))]
        for k_ in range(0, len(p), 512):
            j = p[k_:k_ + 512]; loss = (wt[j] * (m_(j) - yt[j]) ** 2).mean(); opt.zero_grad(); loss.backward(); opt.step()
        m_.eval()
        with torch.no_grad():
            pv = m_(torch.from_numpy(va)).numpy() / 40
        # shrink the prediction by the best factor on the validation decks
        sh = max(0.0, (pv * rb[va]).mean() / (pv * pv).mean()) if (pv * pv).mean() > 0 else 0.0; v = cap(sh * pv, va)[0]
        if v > best[0]:
            with torch.no_grad():
                best = (v, sh * m_(torch.arange(N)).numpy() / 40, e_)
    return best


t0 = time.time()
for nm, make, wds in (("DeepSets (rules vectors + free vectors + bins)", lambda: DS(), (.01, .1, 1.)), ("DeepSets (rules vectors + bins, no per-card vectors)", lambda: DS(free=False), (.01, .3)),
                      ("factorisation machine, rank 8", lambda: FM(8), (.1, 1., 3.))):
    P = []; vs = []
    for wd in wds:
        r_ = [train(make, wd, sd, 30) for sd in range(2)]; vs.append((np.mean([x[0] for x in r_]), wd)); P.append(np.mean([x[1] for x in r_], 0))
    j = int(np.argmax([v[0] for v in vs])); report(f"{nm} (wd {vs[j][1]}, 2 seeds, {time.time()-t0:.0f}s)", P[j][te]); np.save(D / ("res-" + nm.split(" ")[0] + nm[-6:].strip(" ()") + ".npy"), P[j])
