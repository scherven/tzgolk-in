"""Critic diagnostics for a play run: fresh games from the run's latest weights,
then (1) how well the critic and the policy's value head predict the outcome,
by game stage and decision kind, with calibration and zero-sum checks;
(2) a life-total baseline; (3) the overfitting test: train a copy of the net on
the value losses only, the way ppo does (3 epochs, minibatch 4096, lr 3e-4),
on batch A, and score it on held-out batch B after each epoch.

usage: python3.12 mtg/tools/critic_diag.py RUN_DIR OUT_JSON [games]

It plays 2 x GAMES fresh games (about a minute on the PC) and trains three
throwaway copies of the net (a few minutes on a GPU). Written for the play
layer: 2 seats, life totals at obs[48] and obs[72].
"""
import copy, json, os, subprocess, sys, tempfile, time
from pathlib import Path
import numpy as np
import torch

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from model import Net, export, entity_table  # noqa: E402
from shards import load_iteration, Ragged  # noqa: E402

run = Path(sys.argv[1]); out_json = Path(sys.argv[2]); games = int(sys.argv[3]) if len(sys.argv) > 3 else 1000
dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
cfg = json.loads((run / "config.json").read_text())
pinned = Path(cfg["bin"])
# The run's own environment (MTG_FORMAT, data files), as trainctl keeps it.
os.environ.update({k: v.replace("{repo}", str(REPO)) for k, v in json.loads((run / "env.json").read_text()).items()})
spec = json.loads(subprocess.run([str(pinned), "spec"], capture_output=True, text=True, check=True).stdout)
ent = entity_table(pinned, run / "entities.f32", spec)
st = torch.load(run / "state.pt", weights_only=False, map_location="cpu")
model = Net(spec, **st["arch"]); model.load_state_dict(st["model"]); model.set_entities(ent); model.to(dev).eval()
print("weights from iteration", st["iter"], flush=True)

env = dict(os.environ)
tmp = Path(tempfile.mkdtemp(prefix="critic-diag-"))
net = tmp / "net.safetensors"; export(model, net, "critic diag", st["iter"])


def collect(name, seed):
    d = tmp / name
    t = time.time()
    subprocess.run([str(pinned), "collect", "--net", str(net), "--out", str(d), "--games", str(games), "--players", "2",
                    "--threads", str(os.cpu_count()), "--seed", str(seed)], check=True, env=env,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    b = load_iteration(d, spec)
    print(f"collected {name}: {b['n_games']} games, {len(b['act'])} records in {time.time() - t:.0f}s", flush=True)
    return b


A, B = collect("A", 777_001), collect("B", 777_002)


def forward(m, b, rows):
    sl = torch.from_numpy(rows).to(dev)
    def sp(kc, kv):
        v, rr, _, _ = Ragged(b[kv], b[kc]).take(rows)
        return torch.from_numpy(v).to(dev), torch.from_numpy(rr).to(dev)
    obs = torch.from_numpy(b["obs"][rows]).to(dev); hid = torch.from_numpy(b["hid"][rows]).to(dev)
    _, v, c, _ = m(obs, hid, None, sp("nsp", "sp"), sp("nhsp", "hsp"))
    return v, c


def predict(m, b):
    m.eval(); n = len(b["act"]); V = np.zeros((n, 2), np.float32); C = np.zeros((n, 2), np.float32)
    with torch.no_grad():
        for i in range(0, n, 8192):
            r = np.arange(i, min(i + 8192, n)); v, c = forward(m, b, r)
            V[r] = v.cpu().numpy(); C[r] = c.cpu().numpy()
    return V, C


def ev(real, pred):
    return float(1 - np.var(real - pred) / max(np.var(real), 1e-9))


def stage(b):
    """Each record's position in its seat's decision sequence, 0..1."""
    n = len(b["act"]); pos = np.zeros(n); key = b["game"] * 2 + b["mover"]
    order = np.lexsort((np.arange(n), key)); k = key[order]
    brk = np.flatnonzero(k[1:] != k[:-1]) + 1
    for seq in np.split(order, brk):
        pos[seq] = np.arange(len(seq)) / max(1, len(seq) - 1)
    return pos


res = {"iter": st["iter"], "games": games}
for name, b in (("A", A), ("B", B)):
    V, C = predict(model, b)
    real = b["score_rel"][:, 0] - b["score_rel"][:, 1]           # margin, as ppo's `real`
    cm, vm = C[:, 0] - C[:, 1], V[:, 0] - V[:, 1]
    pos = stage(b); turn = b["obs"][:, 0].astype(int)
    r = {"records": int(len(real)), "real_var": float(np.var(real)), "draw_share": float(np.mean(real == 0)),
         "ev_critic": ev(real, cm), "ev_value_head": ev(real, vm),
         "corr_critic": float(np.corrcoef(real, cm)[0, 1]), "corr_value_head": float(np.corrcoef(real, vm)[0, 1]),
         "critic_seat_sum_mean": float((C[:, 0] + C[:, 1]).mean()), "critic_seat_sum_std": float((C[:, 0] + C[:, 1]).std()),
         "critic_abs_mean": float(np.abs(cm).mean()), "critic_std": float(cm.std()),
         "mse_critic": float(np.mean((real - cm) ** 2)), "mse_zero": float(np.mean(real ** 2)),
         "mse_seat0": float(np.mean((b["score_rel"][:, 0] - C[:, 0]) ** 2))}
    r["by_stage"] = {f"{lo:.1f}-{lo + .2:.1f}": {"n": int(m.sum()), "ev_critic": ev(real[m], cm[m]), "ev_value_head": ev(real[m], vm[m]),
                                              "corr_critic": float(np.corrcoef(real[m], cm[m])[0, 1])}
                     for lo in np.arange(0, 1, .2) for m in [(pos >= lo) & (pos < lo + .2 + (lo >= .8))]}
    r["by_kind"] = {spec["kind_names"][k]: {"n": int(m.sum()), "ev_critic": ev(real[m], cm[m])}
                    for k in range(len(spec["kind_names"])) for m in [b["kind"] == k] if m.sum() > 200}
    r["by_turn"] = {f"{t0}-{t0 + 3}": {"n": int(m.sum()), "ev_critic": ev(real[m], cm[m]), "corr_critic": float(np.corrcoef(real[m], cm[m])[0, 1])}
                    for t0 in range(0, 24, 4) for m in [(turn >= t0) & (turn < t0 + 4)] if m.sum() > 500}
    # Calibration: predicted margin bins vs the mean outcome.
    bins = np.clip(((cm + 2) / 4 * 8).astype(int), 0, 7)
    r["calibration"] = [{"pred_mean": float(cm[bins == k].mean()), "real_mean": float(real[bins == k].mean()), "n": int((bins == k).sum())}
                        for k in range(8) if (bins == k).sum() > 100]
    # Life-total baseline: least squares on life difference (and per stage), fitted on A.
    life = b["obs"][:, 48].astype(float) - b["obs"][:, 72].astype(float)
    b["_life"], b["_pos"], b["_real"], b["_cm"] = life, pos, real, cm
    res[name] = r

X = lambda b: np.stack([np.ones_like(b["_life"]), b["_life"], b["_life"] * b["_pos"], b["_pos"]], 1)
w, *_ = np.linalg.lstsq(X(A), A["_real"], rcond=None)
res["life_baseline_ev_B"] = ev(B["_real"], X(B) @ w)
res["life_baseline_ev_B_late"] = ev(B["_real"][B["_pos"] > .6], (X(B) @ w)[B["_pos"] > .6])
# Outcome by game, for the share of variance that is between-game.
print(json.dumps({k: v for k, v in res.items() if k in ("A", "B")}["B"], indent=1)[:3000], flush=True)
print("life baseline ev on B:", res["life_baseline_ev_B"], "late:", res["life_baseline_ev_B_late"], flush=True)

# (3) Overfitting: value losses only, ppo's shape.
def train_test(lr, epochs, wd=0.0, label=""):
    m = copy.deepcopy(model); m.train()
    opt = torch.optim.AdamW(m.parameters(), lr=lr, weight_decay=wd) if wd else torch.optim.Adam(m.parameters(), lr=lr)
    tS = torch.from_numpy(A["score_rel"]).to(dev)
    n = len(A["act"]); rng = np.random.default_rng(0); curve = []
    for ep in range(epochs + 1):
        if ep:
            m.train(); perm = rng.permutation(n)
            for i in range(0, n, 4096):
                r = perm[i:i + 4096]; v, c = forward(m, A, r)
                loss = ((c - tS[r]) ** 2).mean() + 0.5 * ((v - tS[r]) ** 2).mean()
                opt.zero_grad(); loss.backward(); torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step()
        _, CA = predict(m, A); _, CB = predict(m, B)
        curve.append({"epoch": ep, "train_vl": float(np.mean((CA - A["score_rel"]) ** 2)), "train_ev": ev(A["_real"], CA[:, 0] - CA[:, 1]),
                      "heldout_vl": float(np.mean((CB - B["score_rel"]) ** 2)), "heldout_ev": ev(B["_real"], CB[:, 0] - CB[:, 1])})
        print(label, curve[-1], flush=True)
    return curve

res["overfit_ppo_shape"] = train_test(3e-4, 6, label="lr3e-4")
res["overfit_low_lr"] = train_test(3e-5, 6, label="lr3e-5")
res["overfit_wd"] = train_test(3e-4, 6, wd=0.1, label="lr3e-4 wd0.1")
out_json.write_text(json.dumps(res, indent=1))
print("wrote", out_json)
