"""Held-out fits of "who wins" from several input sets, by game-turn band, with paired bootstrap over games.
usage: NOISE_RUN=RUN python value_fit.py DATA_DIR FEAT_DIR OUT_JSON [seeds=3]
Train chunks 0-12, early stopping on 13, test 14-19 (whole games in one part only). Inputs:
  count   the six-number count (mine minus theirs: life, hand, lands, creatures, power, toughness) + turn, active, phase, stack
  race    count + the hand-computed race features (race_features.py)
  obs     the net's dense observation (576 bytes, scaled as the net scales it)
  obsrace obs + race
  head / critic   the net's own public value head and its critic (which also gets 4 numbers about the hidden hand), each put
                  through a 2-parameter logistic fit on the training chunks so that all rows are on the same scale
Measure: explained variance of the win (1/0, draw 0.5) on test records, and the share on the correct side."""
import json, os, sys
from pathlib import Path
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg" / "tools")); sys.path.insert(0, str(REPO / "selfplay" / "train"))
from ppo_noise import load_net  # noqa: E402
from shards import load_iteration, Ragged  # noqa: E402

data, feat, out_json = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]); seeds = int(sys.argv[4]) if len(sys.argv) > 4 else 3
dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
spec = json.loads((data / "spec.json").read_text())
m = load_net(os.environ.get("NOISE_NET"), dev)
scale = torch.tensor(spec["obs_scale"], dtype=torch.float32)
parts = {k: [] for k in ("count", "race", "obs", "head", "critic", "y", "turn", "game", "chunk")}
goff = 0
for f in sorted(feat.glob("c[0-9][0-9][0-9].npz")):
    z = np.load(f); ci = int(f.stem[1:]); b = load_iteration(data / f.stem, spec); n = len(b["act"])
    assert n == len(z["real"])
    V = np.zeros(n, np.float32); C = np.zeros(n, np.float32)
    with torch.no_grad():
        for i in range(0, n, 16384):
            rows = np.arange(i, min(i + 16384, n))
            def sp(kc, kv):
                v, rr, _, _ = Ragged(b[kv], b[kc]).take(rows)
                return torch.from_numpy(v).to(dev), torch.from_numpy(rr).to(dev)
            _, v, c, _ = m(torch.from_numpy(b["obs"][rows]).to(dev), torch.from_numpy(b["hid"][rows]).to(dev), None, sp("nsp", "sp"), sp("nhsp", "hsp"))
            V[rows] = (v[:, 0] - v[:, 1]).cpu().numpy(); C[rows] = (c[:, 0] - c[:, 1]).cpu().numpy()
    extra = np.concatenate([z["turn"][:, None] / 10.0, z["active"][:, None], z["phase"], z["stack"][:, None]], 1).astype(np.float32)
    parts["count"].append(np.concatenate([z["count"] / 5.0, extra], 1)); parts["race"].append(z["race"] / 5.0)
    parts["obs"].append(b["obs"]); parts["head"].append(V); parts["critic"].append(C)
    parts["y"].append((np.sign(z["real"]) + 1) / 2); parts["turn"].append(z["turn"]); parts["game"].append(z["game"] + goff)
    parts["chunk"].append(np.full(n, ci)); goff += int(z["game"].max()) + 1
    print("loaded", f.stem, flush=True)
P = {k: np.concatenate(v) for k, v in parts.items()}
y = torch.from_numpy(P["y"].astype(np.float32)).to(dev)
tr, va, te = (np.flatnonzero(x) for x in (P["chunk"] <= 12, P["chunk"] == 13, P["chunk"] >= 14))
print(f"records train {len(tr)} val {len(va)} test {len(te)}", flush=True)
count, race = torch.from_numpy(P["count"]).to(dev), torch.from_numpy(P["race"]).to(dev)
obs8 = torch.from_numpy(P["obs"]).to(dev)
SETS = {"count": lambda r: count[r], "race": lambda r: torch.cat([count[r], race[r]], 1),
        "obs": lambda r: obs8[r].float() * scale.to(dev), "obsrace": lambda r: torch.cat([obs8[r].float() * scale.to(dev), race[r]], 1)}


def fit(name, seed):
    torch.manual_seed(seed); get = SETS[name]; d = get(torch.arange(2, device=dev)).shape[1]
    net = nn.Sequential(nn.Linear(d, 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 1)).to(dev)
    opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-4)
    best, best_sd, bad = 9.0, None, 0
    trd = torch.from_numpy(tr).to(dev); vad = torch.from_numpy(va).to(dev)
    for ep in range(30):
        net.train(); perm = trd[torch.randperm(len(trd), device=dev)]
        for i in range(0, len(perm), 4096):
            r = perm[i:i + 4096]; loss = F.binary_cross_entropy_with_logits(net(get(r))[:, 0], y[r])
            opt.zero_grad(); loss.backward(); opt.step()
        net.eval()
        with torch.no_grad():
            vl = float(np.mean([F.binary_cross_entropy_with_logits(net(get(vad[i:i + 65536]))[:, 0], y[vad[i:i + 65536]]).item() for i in range(0, len(vad), 65536)]))
        if vl < best - 1e-4:
            best, best_sd, bad = vl, {k: v.clone() for k, v in net.state_dict().items()}, 0
        else:
            bad += 1
            if bad >= 3:
                break
    net.load_state_dict(best_sd); net.eval(); ted = torch.from_numpy(te).to(dev)
    with torch.no_grad():
        p = torch.cat([torch.sigmoid(net(get(ted[i:i + 65536]))[:, 0]) for i in range(0, len(ted), 65536)]).cpu().numpy()
    print(f"{name} seed {seed}: val loss {best:.4f} after {ep + 1 - bad} passes", flush=True)
    return p


def platt(v):
    x = torch.from_numpy(v).to(dev); a = torch.zeros(2, device=dev, requires_grad=True); opt = torch.optim.LBFGS([a], max_iter=100)
    trd = torch.from_numpy(tr).to(dev)
    def closure():
        opt.zero_grad(); l = F.binary_cross_entropy_with_logits(a[0] * x[trd] + a[1], y[trd]); l.backward(); return l
    opt.step(closure)
    return torch.sigmoid(a[0] * x[te] + a[1]).detach().cpu().numpy()


pred = {name: np.mean([fit(name, s) for s in range(seeds)], 0) for name in SETS}
pred["head"], pred["critic"] = platt(P["head"]), platt(P["critic"])
yt, turn, game = P["y"][te], P["turn"][te], P["game"][te]
BANDS = [(1, 4), (5, 8), (9, 12), (13, 16), (17, 22), (23, 99), (1, 99)]
ug, gi = np.unique(game, return_inverse=True); rng = np.random.default_rng(0)


def ev(mask, p, w=None):
    w = np.ones(mask.sum()) if w is None else w; yy = yt[mask]; mu = np.average(yy, weights=w)
    return 1 - np.average((yy - p[mask]) ** 2, weights=w) / max(np.average((yy - mu) ** 2, weights=w), 1e-9)


res = {"records": {"train": len(tr), "val": len(va), "test": len(te)}, "test_games": len(ug), "bands": {}}
for lo, hi in BANDS:
    mask = (turn >= lo) & (turn <= hi); row = {"n": int(mask.sum())}
    for name, p in pred.items():
        row[name] = {"ev": float(ev(mask, p)), "side": float(np.mean((p[mask] > 0.5) == (yt[mask] > 0.5)))}
    # Paired bootstrap over games for the differences that decide.
    boots = {k: [] for k in ("race-count", "obsrace-obs", "race-head", "race-critic", "obs-head", "race-obs")}
    for _ in range(300):
        w = np.bincount(rng.integers(0, len(ug), len(ug)), minlength=len(ug))[gi][mask].astype(float)
        e = {name: ev(mask, p, w) for name, p in pred.items()}
        for k in boots:
            a, b_ = k.split("-"); boots[k].append(e[a] - e[b_])
    row["diff"] = {k: [float(np.mean(v)), float(np.percentile(v, 2.5)), float(np.percentile(v, 97.5))] for k, v in boots.items()}
    res["bands"][f"{lo}-{hi}"] = row
    print(f"turns {lo}-{hi} n {row['n']}: " + "  ".join(f"{k} {row[k]['ev']:.3f}/{row[k]['side']:.2f}" for k in pred), flush=True)
    print("   " + "  ".join(f"{k} {v[0]:+.3f} [{v[1]:+.3f},{v[2]:+.3f}]" for k, v in row["diff"].items()), flush=True)
out_json.write_text(json.dumps(res, indent=1))
