"""How much of the value change across a combat declaration can be read from the declaration?
usage: python declaration_fit.py DATA_DIR CRITQ_DIR OUT_JSON [kind=attack|block] [V_DIR]
V_DIR (added for 2026-12-22-mtg-credit-critic-combat-sight): take V from another critic's directory; the per-step residuals then read 0.
A declaration = a run of consecutive attack (or block) steps of one seat in one game turn. Its change: V at the seat's first
decision after the run (or the result) minus V at the run's first step, V from the cross-fitted critic in CRITQ_DIR.
Fits (MLP 2x256, squared error; train chunks 0-12, early stop on 13, test 14-19), share of the change explained on test:
  state     the observation and hidden-hand numbers at the first step (control: should explain about nothing)
  decl      state + the chosen options' feature rows pooled over the run (sum, mean, the last step's row, number of steps)
  seen      state + every legal option's feature row at the first and the last step, pooled (mean and max): what the position
            holds that the observation doesn't show (in steps mode the fight's numbers are on the options), whatever was chosen.
            Added after the first run, where `decl` beat `state` by a lot for blocks: some of that was the incoming attack, which
            the observation doesn't show, and not the choice. The choice's own part is `decl` (now on top of `seen`) minus `seen`.
  steps     no fit: the sum of the per-step action-critic residuals (Q - V of CRITQ_DIR) over the run
Runs with a single step are reported apart from runs of two or more."""
import json, sys
from pathlib import Path
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration, Ragged
from ppo import margin_rel

data, critq, out_json = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]); kind_name = sys.argv[4] if len(sys.argv) > 4 else "attack"; vdir = Path(sys.argv[5]) if len(sys.argv) > 5 else None
spec = json.loads((data / "spec.json").read_text()); KIND = spec["kind_names"].index(kind_name)
dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
osc, hsc, asc = (np.array(spec[k], np.float32) for k in ("obs_scale", "hidden_scale", "action_scale"))
X0, XD, XS, Y, S, CH, NS = [], [], [], [], [], [], []
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); n = len(b["act"]); v = np.load((vdir or critq) / f"{d.name}.npy"); q = v if vdir else np.load(critq / f"q-{d.name}.npy")
    real = margin_rel(b["score_rel"], b["n"]); turn = b["obs"][:, 0]
    chosen = Ragged(b["afeat"], b["nlegal"]).first(b["act"]).astype(np.float32) * asc       # the taken option's feature row
    key = b["game"].astype(np.int64) * 2 + b["mover"]
    order = np.lexsort((np.arange(n), key)); k = key[order]; kd = b["kind"][order]; tt = turn[order]
    is_k = kd == KIND
    prev_same = np.r_[False, (k[1:] == k[:-1]) & is_k[:-1] & (tt[1:] == tt[:-1])]
    start = is_k & ~prev_same                                                              # first step of a run
    run_id = np.cumsum(start) - 1
    idx = np.flatnonzero(is_k); rid = run_id[idx]; R = int(start.sum())
    first = np.flatnonzero(start); steps = np.bincount(rid, minlength=R)
    last_pos = first + steps - 1
    nxt_pos = last_pos + 1
    has_next = (nxt_pos < n) & (k[np.minimum(nxt_pos, n - 1)] == k[last_pos])
    v_after = np.where(has_next, v[order[np.minimum(nxt_pos, n - 1)]], real[order[last_pos]])
    y = v_after - v[order[first]]
    rows = order[idx]
    summ = np.zeros((R, chosen.shape[1]), np.float32); np.add.at(summ, rid, chosen[rows])
    s_res = np.bincount(rid, weights=(q - v)[rows], minlength=R)
    af = b["afeat"].astype(np.float32) * asc; offs = np.r_[0, np.cumsum(b["nlegal"])][:-1]
    pool = lambda recs: np.concatenate([np.add.reduceat(af, offs, 0)[recs] / b["nlegal"][recs][:, None], np.maximum.reduceat(af, offs, 0)[recs]], 1)
    XS.append(np.concatenate([pool(order[first]), pool(order[last_pos])], 1).astype(np.float32))
    feat = np.concatenate([summ, summ / steps[:, None], chosen[order[last_pos]], steps[:, None] / 4.0], 1)
    X0.append(np.concatenate([b["obs"][order[first]] * osc, b["hid"][order[first]] * hsc], 1).astype(np.float32)); XD.append(feat.astype(np.float32))
    Y.append(y.astype(np.float32)); S.append(s_res.astype(np.float32)); CH.append(np.full(R, int(d.name[1:]))); NS.append(steps)
    print(d.name, R, "declarations", flush=True)
X0, XD, XS, Y, S, CH, NS = map(np.concatenate, (X0, XD, XS, Y, S, CH, NS))
tr, va, te = (np.flatnonzero(m) for m in (CH <= 12, CH == 13, CH >= 14))
y_t = torch.from_numpy(Y).to(dev)


def fit(X, seed):
    torch.manual_seed(seed); mu, sd_ = X[tr].mean(0), X[tr].std(0) + 1e-3
    x = torch.from_numpy(np.clip((X - mu) / sd_, -8, 8).astype(np.float32)).to(dev)   # the first run's sums were unbounded and a few test rows blew up
    net = nn.Sequential(nn.Linear(X.shape[1], 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 256), nn.ReLU(), nn.Linear(256, 1)).to(dev)
    opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-2); best, sd, bad = 9e9, None, 0
    trd, vad, ted = (torch.from_numpy(i).to(dev) for i in (tr, va, te))
    for ep in range(40):
        net.train(); perm = trd[torch.randperm(len(trd), device=dev)]
        for i in range(0, len(perm), 4096):
            r = perm[i:i + 4096]; loss = F.mse_loss(net(x[r])[:, 0], y_t[r]); opt.zero_grad(); loss.backward(); opt.step()
        net.eval()
        with torch.no_grad():
            vl = F.mse_loss(net(x[vad])[:, 0], y_t[vad]).item()
        if vl < best - 1e-6:
            best, sd, bad = vl, {k_: v_.clone() for k_, v_ in net.state_dict().items()}, 0
        else:
            bad += 1
            if bad >= 4:
                break
    net.load_state_dict(sd); net.eval()
    with torch.no_grad():
        return net(x[ted])[:, 0].cpu().numpy()


pred = {"state": np.mean([fit(X0, s) for s in range(3)], 0), "seen1": np.mean([fit(np.concatenate([X0, XS[:, :XS.shape[1] // 2]], 1), s) for s in range(3)], 0),  # first step's options only: the last step's rows depend on the steps chosen before it
        "seen": np.mean([fit(np.concatenate([X0, XS], 1), s) for s in range(3)], 0),
        "decl": np.mean([fit(np.concatenate([X0, XS, XD], 1), s) for s in range(3)], 0), "steps": S[te]}
yt, ns = Y[te], NS[te]; rng = np.random.default_rng(0); res = {"kind": kind_name, "declarations": {"train": len(tr), "test": len(te)}, "steps_per_declaration": float(NS.mean())}
for name, m in (("all", np.ones(len(te), bool)), ("one step", ns == 1), ("two or more", ns >= 2), ("four or more", ns >= 4)):
    row = {"n": int(m.sum()), "sd_change": float(yt[m].std())}
    for k_, p in pred.items():
        r2 = lambda idx: 1 - np.mean((yt[idx] - p[idx]) ** 2) / np.var(yt[idx])
        ii = np.flatnonzero(m); bs = [r2(rng.choice(ii, len(ii))) for _ in range(200)]
        row[k_] = {"explained": float(r2(ii)), "lo": float(np.percentile(bs, 2.5)), "hi": float(np.percentile(bs, 97.5)), "corr": float(np.corrcoef(yt[ii], p[ii])[0, 1])}
    res[name] = row
    print(f"{name:13s} n {row['n']:7d} sd {row['sd_change']:.3f}  " + "  ".join(f"{k_} {row[k_]['explained']:+.4f} [{row[k_]['lo']:+.4f},{row[k_]['hi']:+.4f}] r {row[k_]['corr']:.3f}" for k_ in pred), flush=True)
out_json.write_text(json.dumps(res, indent=1))
