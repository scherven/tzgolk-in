"""Cross-fitted value estimates in margin units, with and without the options' rows, for ppo_noise.py --critic.
usage: python crit_cross.py DATA_DIR OUT_ROOT   -> OUT_ROOT/crit-dense2/cNNN.npy and OUT_ROOT/crit-opt/cNNN.npy
5 folds over the 20 chunks (4 chunks a fold; within the other 16, the last one is for early stopping). MLP 2x256, squared
error to the result (win +2, loss -2, as the trainer's critic), 2 seeds averaged. Inputs as critic_options.py of
2026-12-22-mtg-critic-sees-options: dense = observation + hidden-hand numbers; opt = dense + the options' rows pooled."""
import json, sys
from pathlib import Path
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration
from ppo import margin_rel
data, root = Path(sys.argv[1]), Path(sys.argv[2]); spec = json.loads((data / "spec.json").read_text()); dev = torch.device("cuda")
osc, hsc, asc = (np.array(spec[k], np.float32) for k in ("obs_scale", "hidden_scale", "action_scale"))
D, O, Y, C, names = [], [], [], [], []
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); n = len(b["act"])
    af = b["afeat"].astype(np.float32) * asc; offs = np.r_[0, np.cumsum(b["nlegal"])][:-1]
    O.append(np.concatenate([np.add.reduceat(af, offs, 0) / b["nlegal"][:, None], np.maximum.reduceat(af, offs, 0), np.log1p(b["nlegal"])[:, None]], 1).astype(np.float16))
    D.append(np.concatenate([b["obs"] * osc, b["hid"] * hsc], 1).astype(np.float16)); Y.append(margin_rel(b["score_rel"], b["n"]).astype(np.float32))
    C.append(np.full(n, len(names))); names.append(d.name)
D, O, Y, C = map(np.concatenate, (D, O, Y, C))
Dt, Ot, y = torch.from_numpy(D).to(dev), torch.from_numpy(O).to(dev), torch.from_numpy(Y).to(dev)
for kind in ("dense2", "opt"):
    out = np.zeros(len(Y), np.float32); (root / f"crit-{kind}").mkdir(parents=True, exist_ok=True)
    for f in range(5):
        test = (C % 5) == f; rest = np.unique(C[~test]); val = C == rest[-1]
        tr, va, te = (torch.from_numpy(np.flatnonzero(m)).to(dev) for m in (~test & ~val, val, test))
        mu, sd = Ot[tr].float().mean(0), Ot[tr].float().std(0) + 1e-3
        get = (lambda r: Dt[r].float()) if kind == "dense2" else (lambda r: torch.cat([Dt[r].float(), ((Ot[r].float() - mu) / sd).clamp(-8, 8)], 1))
        acc = torch.zeros(len(te), device=dev)
        for seed in range(2):
            torch.manual_seed(seed * 10 + f)
            net = nn.Sequential(nn.Linear(get(tr[:2]).shape[1], 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 256), nn.ReLU(), nn.Dropout(0.1), nn.Linear(256, 1)).to(dev)
            opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-4); best, bsd, bad = 9e9, None, 0
            def run(rows):
                with torch.no_grad():
                    return torch.cat([net(get(rows[i:i + 65536]))[:, 0] for i in range(0, len(rows), 65536)])
            for ep in range(30):
                net.train(); perm = tr[torch.randperm(len(tr), device=dev)]
                for i in range(0, len(perm), 8192):
                    r = perm[i:i + 8192]; loss = F.mse_loss(net(get(r))[:, 0], y[r]); opt.zero_grad(); loss.backward(); opt.step()
                net.eval(); vl = F.mse_loss(run(va), y[va]).item()
                if vl < best - 1e-5: best, bsd, bad = vl, {k: v.clone() for k, v in net.state_dict().items()}, 0
                else:
                    bad += 1
                    if bad >= 3: break
            net.load_state_dict(bsd); net.eval(); acc += run(te) / 2
        out[test] = acc.cpu().numpy()
        print(kind, "fold", f, "EV", round(1 - float(np.mean((Y[test] - out[test]) ** 2) / np.var(Y[test])), 4), flush=True)
    print(kind, "EV all", round(1 - float(np.mean((Y - out) ** 2) / np.var(Y)), 4), flush=True)
    for i, nme in enumerate(names):
        np.save(root / f"crit-{kind}" / f"{nme}.npy", out[C == i])
