"""Cross-fitted state value V and action value Q on logged self-play, for ppo_noise.py's qgae variants.
usage: NOISE_RUN=RUN python q_fit.py --data DIR --net NET --out DIR [--folds 5] [--epochs 4]
Writes OUT/cNNN.npy (V, margin units: win +2, loss -2), OUT/q-cNNN.npy (Q of the action taken), OUT/folds.json, OUT/log.jsonl.
Model: a state trunk on the dense observation and the 4 hidden-hand numbers (as ppo.py's critic sees), a value logit vl, and per
legal action a residual r(s, a) from the trunk, the action's feature row and an embedding of its id. Q's logit for the action
taken is vl + r(a) - sum_b pi(b|s) r(b): centred under the collecting policy, so Q and V agree on average. V written out is
sum_b pi(b) Q(s, b), so Q - V is an expected-SARSA advantage. Loss: log-loss on who won, for vl and for the taken action's Q
(vl detached there). Fold = chunk number mod FOLDS; a fold's games are judged by a model that never saw them."""
import argparse, json, os, sys, time
from pathlib import Path
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg" / "tools")); sys.path.insert(0, str(REPO / "selfplay" / "train"))
from ppo_noise import Chunk, chunk_dirs, load_net  # noqa: E402

ap = argparse.ArgumentParser(); ap.add_argument("--data", type=Path); ap.add_argument("--net"); ap.add_argument("--out", type=Path)
ap.add_argument("--folds", type=int, default=5); ap.add_argument("--epochs", type=int, default=4); ap.add_argument("--width", type=int, default=256)
a = ap.parse_args(); a.out.mkdir(parents=True, exist_ok=True)
dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
m = load_net(a.net, dev); spec = m.spec
ds = chunk_dirs(a.data, None)
obs, hid, y, afe, ids, pi, cnt, act, names, ns = [], [], [], [], [], [], [], [], [], []
seat_key, real_all, goff = [], [], 0
for d in ds:
    ch = Chunk(d, spec, dev); b = ch.b; probs = []
    with torch.no_grad():
        for i in range(0, ch.n, 8192):
            rows = np.arange(i, min(i + 8192, ch.n)); lp, mask, _ = ch.fwd(m, rows)
            probs.append(lp.exp()[mask].cpu().numpy())      # row-major over the mask = the ragged order
    obs.append(b["obs"]); hid.append(b["hid"]); y.append((np.sign(ch.real) + 1) / 2); afe.append(b["afeat"]); ids.append(b["legal"])
    pi.append(np.concatenate(probs)); cnt.append(b["nlegal"]); act.append(b["act"]); names.append(d.name); ns.append(ch.n)
    assert len(pi[-1]) == len(b["legal"])
    seat_key.append((b["game"] + goff) * 2 + b["mover"]); real_all.append(ch.real); goff += b["n_games"]
    del ch; print("loaded", d.name, flush=True)
chunk_of = np.repeat(np.arange(len(ds)), ns)
obs = torch.from_numpy(np.concatenate(obs)).to(dev); hid = torch.from_numpy(np.concatenate(hid)).to(dev)
y = torch.from_numpy(np.concatenate(y).astype(np.float32)).to(dev)
afe = torch.from_numpy(np.concatenate(afe)).to(dev); ids = torch.from_numpy(np.concatenate(ids).astype(np.int64)).to(dev)
pi = torch.from_numpy(np.concatenate(pi)).to(dev)
cnt_np = np.concatenate(cnt); cnt_t = torch.from_numpy(cnt_np).to(dev); off = torch.from_numpy(np.r_[0, np.cumsum(cnt_np)]).to(dev)
act = torch.from_numpy(np.concatenate(act)).to(dev)
osc = torch.tensor(spec["obs_scale"], device=dev); hsc = torch.tensor(spec["hidden_scale"], device=dev); asc = torch.tensor(spec["action_scale"], device=dev)
N = len(y); print(N, "records,", len(pi), "legal actions", flush=True)


class QV(nn.Module):
    def __init__(s, w):
        super().__init__()
        s.trunk = nn.Sequential(nn.Linear(spec["d_obs"] + spec["d_hidden"], w), nn.ReLU(), nn.Dropout(0.1), nn.Linear(w, w), nn.ReLU())
        s.v = nn.Linear(w, 1); s.emb = nn.Embedding(spec["n_actions"], 32); s.a1 = nn.Linear(spec["d_action"] + 32, w)
        s.r = nn.Sequential(nn.ReLU(), nn.Dropout(0.1), nn.Linear(w, w), nn.ReLU(), nn.Linear(w, 1))
        s.hmix = nn.Linear(w, w)
        nn.init.zeros_(s.r[-1].weight); nn.init.zeros_(s.r[-1].bias)

    def forward(s, rows):
        """-> vl per record; centred r per legal action (flat), the record of each, its probability, the flat index of the action taken."""
        h = s.trunk(torch.cat([obs[rows].float() * osc, hid[rows].float() * hsc], 1)); vl = s.v(h)[:, 0]
        c = cnt_t[rows]; rec = torch.repeat_interleave(torch.arange(len(rows), device=dev), c)
        col = torch.arange(len(rec), device=dev) - torch.repeat_interleave(torch.cumsum(c, 0) - c, c)
        flat = off[rows][rec] + col
        r = s.r(s.hmix(h.detach())[rec] + s.a1(torch.cat([afe[flat].float() * asc, F.dropout(s.emb(ids[flat]), 0.3, s.training)], 1)))[:, 0]
        p = pi[flat]; mean = torch.zeros(len(rows), device=dev).index_add_(0, rec, p * r)
        taken = (torch.cumsum(c, 0) - c) + act[rows]
        return vl, r - mean[rec], rec, p, taken


def run(net, rows_all, train, opt=None, sched=None):
    net.train(train); tot = [0.0, 0.0, 0]; outs = []
    order = rows_all[torch.randperm(len(rows_all), device=dev)] if train else rows_all
    for i in range(0, len(order), 4096):
        rows = order[i:i + 4096]
        with torch.set_grad_enabled(train):
            vl, rc, rec, p, taken = net(rows)
            ql = vl.detach() + rc[taken]
            lv = F.binary_cross_entropy_with_logits(vl, y[rows]); lq = F.binary_cross_entropy_with_logits(ql, y[rows])
            if train:
                opt.zero_grad(); (lv + lq).backward(); opt.step(); sched.step()
            else:
                qall = 4 * torch.sigmoid(vl[rec] + rc) - 2
                v = torch.zeros(len(rows), device=dev).index_add_(0, rec, p * qall)
                outs.append((v.cpu().numpy(), qall[taken].cpu().numpy()))
        tot[0] += lv.item() * len(rows); tot[1] += lq.item() * len(rows); tot[2] += len(rows)
    return tot[0] / tot[2], tot[1] / tot[2], outs


fold = np.arange(len(ds)) % a.folds
(a.out / "folds.json").write_text(json.dumps({n: int(f) for n, f in zip(names, fold)}))
V = np.zeros(N, np.float32); Q = np.zeros(N, np.float32); log = open(a.out / "log.jsonl", "a")
yn = y.cpu().numpy() * 4 - 2
for f in range(a.folds):
    t0 = time.time(); torch.manual_seed(f)
    tr_ch = [i for i in range(len(ds)) if fold[i] != f]; va_ch = tr_ch[-1]; tr_ch = tr_ch[:-1]
    tr = torch.from_numpy(np.flatnonzero(np.isin(chunk_of, tr_ch))).to(dev); va = torch.from_numpy(np.flatnonzero(chunk_of == va_ch)).to(dev)
    te_np = np.flatnonzero(fold[chunk_of] == f); te = torch.from_numpy(te_np).to(dev)
    net = QV(a.width).to(dev); opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-2)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, 1e-3, total_steps=a.epochs * (len(tr) // 4096 + 1))
    best, sd = 9.0, None
    for ep in range(a.epochs):
        run(net, tr, True, opt, sched); lv, lq, _ = run(net, va, False)
        print(f"fold {f} pass {ep + 1}: val loss V {lv:.4f} Q {lq:.4f}", flush=True)
        if lv + lq < best:
            best, sd = lv + lq, {k: v.clone() for k, v in net.state_dict().items()}
    net.load_state_dict(sd); _, _, outs = run(net, te, False)
    V[te_np] = np.concatenate([o[0] for o in outs]); Q[te_np] = np.concatenate([o[1] for o in outs])
    ev = lambda p: float(1 - np.var(yn[te_np] - p[te_np]) / np.var(yn[te_np]))
    row = {"fold": f, "ev_v": ev(V), "ev_q": ev(Q), "sd_q_minus_v": float(np.std((Q - V)[te_np])), "secs": int(time.time() - t0)}
    print(row, flush=True); log.write(json.dumps(row) + "\n"); log.flush()
# Stage 2 (added after the first fit: trained on the result alone, the residual learned nothing, Q - V had sd 0.01).
# The residual is now fitted to the one-step change of V, d = V(the seat's next decision, or the result) - V(now), by squared
# error: what an action is worth is learned from the next estimate, not from the result (expected SARSA). Same folds.
seat_key = np.concatenate(seat_key); real_all = np.concatenate(real_all).astype(np.float32)
order = np.lexsort((np.arange(N), seat_key)); k = seat_key[order]
nxt = np.empty(N, np.float32); last = np.r_[k[1:] != k[:-1], True]
nxt[order] = np.where(last, real_all[order], V[np.r_[order[1:], order[-1]]])
delta = torch.from_numpy(nxt - V).to(dev)


class R(nn.Module):
    def __init__(s, w):
        super().__init__()
        s.trunk = nn.Sequential(nn.Linear(spec["d_obs"] + spec["d_hidden"], w), nn.ReLU(), nn.Linear(w, w))
        s.emb = nn.Embedding(spec["n_actions"], 32); s.a1 = nn.Linear(spec["d_action"] + 32, w)
        s.r = nn.Sequential(nn.ReLU(), nn.Dropout(0.1), nn.Linear(w, w), nn.ReLU(), nn.Linear(w, 1))

    def forward(s, rows):
        h = s.trunk(torch.cat([obs[rows].float() * osc, hid[rows].float() * hsc], 1))
        c = cnt_t[rows]; rec = torch.repeat_interleave(torch.arange(len(rows), device=dev), c)
        col = torch.arange(len(rec), device=dev) - torch.repeat_interleave(torch.cumsum(c, 0) - c, c)
        flat = off[rows][rec] + col
        r = s.r(h[rec] + s.a1(torch.cat([afe[flat].float() * asc, F.dropout(s.emb(ids[flat]), 0.3, s.training)], 1)))[:, 0]
        mean = torch.zeros(len(rows), device=dev).index_add_(0, rec, pi[flat] * r)
        return (r - mean[rec])[(torch.cumsum(c, 0) - c) + act[rows]]


def run2(net, rows_all, train, opt=None, sched=None):
    net.train(train); tot, n, outs = 0.0, 0, []
    order = rows_all[torch.randperm(len(rows_all), device=dev)] if train else rows_all
    for i in range(0, len(order), 4096):
        rows = order[i:i + 4096]
        with torch.set_grad_enabled(train):
            pr = net(rows); loss = F.mse_loss(pr, delta[rows])
            if train:
                opt.zero_grad(); loss.backward(); opt.step(); sched.step()
            else:
                outs.append(pr.cpu().numpy())
        tot += loss.item() * len(rows); n += len(rows)
    return tot / n, outs


A = np.zeros(N, np.float32); dn = delta.cpu().numpy(); multi = cnt_np > 1
for f in range(a.folds):
    t0 = time.time(); torch.manual_seed(100 + f)
    tr_ch = [i for i in range(len(ds)) if fold[i] != f]; va_ch = tr_ch[-1]; tr_ch = tr_ch[:-1]
    tr = torch.from_numpy(np.flatnonzero(np.isin(chunk_of, tr_ch) & multi)).to(dev); va = torch.from_numpy(np.flatnonzero((chunk_of == va_ch) & multi)).to(dev)
    te_np = np.flatnonzero(fold[chunk_of] == f); te = torch.from_numpy(te_np).to(dev)
    net = R(a.width).to(dev); opt = torch.optim.AdamW(net.parameters(), 1e-3, weight_decay=1e-2); E2 = 6
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, 1e-3, total_steps=E2 * (len(tr) // 4096 + 1))
    best, sd = 9e9, None
    for ep in range(E2):
        run2(net, tr, True, opt, sched); l, _ = run2(net, va, False)
        if l < best:
            best, sd = l, {k_: v_.clone() for k_, v_ in net.state_dict().items()}
    net.load_state_dict(sd); _, outs = run2(net, te, False); A[te_np] = np.concatenate(outs)
    mm = te_np[multi[te_np]]
    row = {"stage": 2, "fold": f, "r2_of_delta": float(1 - np.mean((dn[mm] - A[mm]) ** 2) / np.var(dn[mm])), "sd_delta": float(dn[mm].std()),
           "sd_adv": float(A[mm].std()), "corr": float(np.corrcoef(dn[mm], A[mm])[0, 1]), "secs": int(time.time() - t0)}
    print(row, flush=True); log.write(json.dumps(row) + "\n"); log.flush()
Q = V + A
o = np.r_[0, np.cumsum(ns)]
for i, n in enumerate(names):
    np.save(a.out / f"{n}.npy", V[o[i]:o[i + 1]]); np.save(a.out / f"q-{n}.npy", Q[o[i]:o[i + 1]])
print("done", flush=True)
