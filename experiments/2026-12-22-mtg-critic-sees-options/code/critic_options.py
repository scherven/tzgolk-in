"""Held-out fits of who wins, with and without the legal options' feature rows, by decision kind.
usage: python critic_options.py DATA_DIR OUT_JSON [seeds=3]
Inputs: `dense` = observation + the hidden-hand numbers (what the run's critic reads); `options` = dense + the legal options'
rows pooled (mean and max over the options) + how many options. MLP 2x256, log-loss, train chunks 0-12, early stop on 13,
test 14-19, seeds averaged. Measure: explained variance of the win (1 / 0.5 / 0) on test records; paired bootstrap over games."""
import json, sys
from pathlib import Path
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration
from ppo import margin_rel
data, out_json = Path(sys.argv[1]), Path(sys.argv[2]); seeds = int(sys.argv[3]) if len(sys.argv) > 3 else 3
spec = json.loads((data / "spec.json").read_text()); dev = torch.device("cuda")
osc, hsc, asc = (np.array(spec[k], np.float32) for k in ("obs_scale", "hidden_scale", "action_scale"))
D, O, Y, K, G, C = [], [], [], [], [], []; goff = 0
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); n = len(b["act"]); real = margin_rel(b["score_rel"], b["n"])
    af = b["afeat"].astype(np.float32) * asc; offs = np.r_[0, np.cumsum(b["nlegal"])][:-1]
    O.append(np.concatenate([np.add.reduceat(af, offs, 0) / b["nlegal"][:, None], np.maximum.reduceat(af, offs, 0), np.log1p(b["nlegal"])[:, None]], 1).astype(np.float16))
    D.append(np.concatenate([b["obs"] * osc, b["hid"] * hsc], 1).astype(np.float16)); Y.append(((np.sign(real) + 1) / 2).astype(np.float32))
    K.append(b["kind"]); G.append(b["game"].astype(np.int64) + goff); C.append(np.full(n, int(d.name[1:]))); goff += int(b["game"].max()) + 1
    print("loaded", d.name, flush=True)
D, O, Y, K, G, C = map(np.concatenate, (D, O, Y, K, G, C))
tr, va, te = (torch.from_numpy(np.flatnonzero(m)).to(dev) for m in (C <= 12, C == 13, C >= 14))
Dt, Ot, y = torch.from_numpy(D).to(dev), torch.from_numpy(O).to(dev), torch.from_numpy(Y).to(dev)
mu, sd = Ot[tr].float().mean(0), Ot[tr].float().std(0) + 1e-3
SETS = {"dense": lambda r: Dt[r].float(), "options": lambda r: torch.cat([Dt[r].float(), ((Ot[r].float() - mu) / sd).clamp(-8, 8)], 1)}


def fit(name, seed):
    torch.manual_seed(seed); get = SETS[name]; d = get(tr[:2]).shape[1]
    net = nn.Sequential(nn.Linear(d, 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 1)).to(dev)
    opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-4); best, bsd, bad = 9.0, None, 0
    def run(rows):
        out = []
        with torch.no_grad():
            for i in range(0, len(rows), 65536):
                out.append(torch.sigmoid(net(get(rows[i:i + 65536]))[:, 0]))
        return torch.cat(out)
    for ep in range(30):
        net.train(); perm = tr[torch.randperm(len(tr), device=dev)]
        for i in range(0, len(perm), 8192):
            r = perm[i:i + 8192]; loss = F.binary_cross_entropy_with_logits(net(get(r))[:, 0], y[r]); opt.zero_grad(); loss.backward(); opt.step()
        net.eval(); vl = F.binary_cross_entropy(run(va), y[va]).item()
        if vl < best - 1e-5: best, bsd, bad = vl, {k: v.clone() for k, v in net.state_dict().items()}, 0
        else:
            bad += 1
            if bad >= 3: break
    net.load_state_dict(bsd); net.eval(); return run(te).cpu().numpy()


pred = {k: np.mean([fit(k, s) for s in range(seeds)], 0) for k in SETS}
tei = te.cpu().numpy(); yt, kt, gt = Y[tei], K[tei], G[tei]; games = np.unique(gt); gi = np.searchsorted(games, gt); rng = np.random.default_rng(0)
def ev(m, w=None):
    out = {}
    for k, p in pred.items():
        ww = np.ones(m.sum()) if w is None else w[m]
        mean = np.average(yt[m], weights=ww); out[k] = 1 - np.average((yt[m] - p[m]) ** 2, weights=ww) / np.average((yt[m] - mean) ** 2, weights=ww)
    return out
res = {}
for name, m in [("all", np.ones(len(yt), bool))] + [(k, kt == i) for i, k in enumerate(spec["kind_names"])]:
    if m.sum() < 5000: continue
    e = ev(m); diffs = []
    for _ in range(200):
        w = np.bincount(rng.integers(0, len(games), len(games)), minlength=len(games))[gi].astype(float); x = ev(m, w); diffs.append(x["options"] - x["dense"])
    res[name] = {"n": int(m.sum()), **e, "diff": e["options"] - e["dense"], "lo": float(np.percentile(diffs, 2.5)), "hi": float(np.percentile(diffs, 97.5))}
    print(f"{name:10s} n {m.sum():8d}  dense {e['dense']:.4f}  options {e['options']:.4f}  diff {res[name]['diff']:+.4f} [{res[name]['lo']:+.4f}, {res[name]['hi']:+.4f}]", flush=True)
out_json.write_text(json.dumps(res, indent=1))
