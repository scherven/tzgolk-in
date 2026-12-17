"""Offline critic study for a play run: which critic designs generalise to
games they never trained on?

Plays a training set (TRAIN games) and a held-out set (1,000 games) with the
run's latest weights, then fits the critic (value losses only, ppo's shape:
lr 3e-4, minibatch 4096, critic loss + 0.5 x value-head loss) under several
designs, and scores each after every epoch on both sets. The score is
explained variance of the outcome margin (as ppo's critic_ev): 0 = no better
than the mean, below 0 = worse.

Designs (see VARIANTS):
- full: the run's net, every weight trains (ppo today)
- detach: the value heads train, the trunk doesn't (ppo --value-detach)
- nolib: as full, but the value pass doesn't see my-library / opponent-seen
  card ids (sparse slots 11 and 12): those spell out both decks, a
  fingerprint of the game
- spdrop: as full, each sparse id dropped with p = 0.3 in training
- small: a fresh small net (width 128, 2 blocks) as its own critic
- small_nolib: the small net without slots 11 and 12
Each at 1k games (one ppo iteration) and some at TRAIN games (a window).

usage: python3.12 mtg/tools/critic_study.py RUN_DIR OUT_DIR [train_games] [bin]

State is kept in OUT_DIR: the collected games (A = train, B = held-out) and
results.json, written after each variant; a rerun skips what is done.
"""
import copy, json, os, subprocess, sys, time
from pathlib import Path
import numpy as np
import torch

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from model import Net, export, entity_table  # noqa: E402
from shards import load_iteration, Ragged  # noqa: E402

run = Path(sys.argv[1]); out = Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
train_games = int(sys.argv[3]) if len(sys.argv) > 3 else 4000
pinned = Path(sys.argv[4]) if len(sys.argv) > 4 else REPO / "mtg/target.nosync/release/mtg-play"
dev = torch.device("cuda" if torch.cuda.is_available() else "mps" if torch.backends.mps.is_available() else "cpu")
os.environ.update({k: v.replace("{repo}", str(REPO)) for k, v in json.loads((run / "env.json").read_text()).items()})
spec = json.loads(subprocess.run([str(pinned), "spec"], capture_output=True, text=True, check=True).stdout)
SLOTS = spec["entity"]["sparse_div"]
ent = entity_table(pinned, out / "entities.f32", spec)
st = torch.load(run / "state.pt", weights_only=False, map_location="cpu")
base = Net(spec, **st["arch"]); base.load_state_dict(st["model"]); base.set_entities(ent); base.to(dev).eval()
print("weights from iteration", st["iter"], "device", dev, flush=True)


def collect(name, games, seed):
    d = out / name
    if not (d / "done").exists():
        net = out / "net.safetensors"; export(base, net, "critic study", st["iter"])
        t = time.time()
        subprocess.run([str(pinned), "collect", "--net", str(net), "--out", str(d), "--games", str(games), "--players", "2",
                        "--threads", str(os.cpu_count()), "--seed", str(seed)], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        (d / "done").write_text("")
        print(f"collected {name}: {games} games in {time.time() - t:.0f}s", flush=True)
    b = load_iteration(d, spec)
    b["real"] = b["score_rel"][:, 0] - b["score_rel"][:, 1]
    b["R_sp"], b["R_hsp"] = Ragged(b["sp"], b["nsp"]), Ragged(b["hsp"], b["nhsp"])
    print(f"{name}: {b['n_games']} games, {len(b['act'])} records", flush=True)
    return b


A = collect("A", train_games, 881_001)
B = collect("B", 1000, 881_002)


def sparse(b, rows, drop_slots=(), p=0.0, rng=None):
    out = []
    for R in (b["R_sp"], b["R_hsp"]):
        v, rr, _, _ = R.take(rows)
        keep = np.ones(len(v), bool)
        if drop_slots:
            keep &= ~np.isin(v % SLOTS, drop_slots)
        if p and rng is not None:
            keep &= rng.random(len(v)) >= p
        out.append((torch.from_numpy(v[keep]).to(dev), torch.from_numpy(rr[keep]).to(dev)))
    return out


def forward(m, b, rows, var, rng=None, train=False):
    sp, hsp = sparse(b, rows, var.get("drop", ()), var.get("p", 0.0) if train else 0.0, rng)
    obs = torch.from_numpy(b["obs"][rows]).to(dev); hid = torch.from_numpy(b["hid"][rows]).to(dev)
    _, v, c, _ = m(obs, hid, None, sp, hsp)
    return v, c


def ev(real, pred):
    return float(1 - np.var(real - pred) / max(np.var(real), 1e-9))


def score(m, b, var, rows=None):
    m.eval(); rows = np.arange(len(b["act"])) if rows is None else rows
    C = np.zeros((len(rows), 2), np.float32)
    with torch.no_grad():
        for i in range(0, len(rows), 8192):
            r = rows[i:i + 8192]; _, c = forward(m, b, r, var)
            C[i:i + len(r)] = c.cpu().numpy()
    return ev(b["real"][rows], C[:, 0] - C[:, 1])


def make(var):
    if var["net"] == "run":
        m = copy.deepcopy(base)
    else:
        m = Net(spec, width=var.get("w", 128), blocks=var.get("b", 2), head=64, ids=True, ent_hidden=128); m.set_entities(ent)
    m.value_detach = var.get("detach", False)
    return m.to(dev)


VARIANTS = [
    ("full_1k", {"net": "run", "games": 1000}),
    ("detach_1k", {"net": "run", "games": 1000, "detach": True}),
    ("nolib_1k", {"net": "run", "games": 1000, "drop": (11, 12)}),
    ("spdrop_1k", {"net": "run", "games": 1000, "p": 0.3}),
    ("small_1k", {"net": "small", "games": 1000}),
    ("small_nolib_1k", {"net": "small", "games": 1000, "drop": (11, 12)}),
    ("full_all", {"net": "run", "games": None}),
    ("detach_all", {"net": "run", "games": None, "detach": True}),
    ("nolib_all", {"net": "run", "games": None, "drop": (11, 12)}),
    ("small_all", {"net": "small", "games": None}),
    ("small_nolib_all", {"net": "small", "games": None, "drop": (11, 12)}),
    # Round 2: the trunk trains, but slower than the heads; where the fingerprint is.
    ("trunklr1e-5_all", {"net": "run", "games": None, "trunk_lr": 1e-5}),
    ("trunklr3e-6_all", {"net": "run", "games": None, "trunk_lr": 3e-6}),
    ("small_dense_all", {"net": "small", "games": None, "drop": tuple(range(16))}),
    ("detach_lr1e-4_all", {"net": "run", "games": None, "detach": True, "lr": 1e-4}),
    # Round 3: the dense-only critic (no card ids) at one iteration's data, and sizes.
    ("small_dense_1k", {"net": "small", "games": 1000, "drop": tuple(range(16))}),
    ("dense_w256b4_all", {"net": "small", "w": 256, "b": 4, "games": None, "drop": tuple(range(16))}),
    ("dense_w64b1_all", {"net": "small", "w": 64, "b": 1, "games": None, "drop": tuple(range(16))}),
]
HEADS = ("value1.", "value2.", "hid_stem.", "critic1.", "critic2.", "critic_lead.", "hsparse.", "aux1.", "aux2.")
EPOCHS = 6
res_path = out / "results.json"
res = json.loads(res_path.read_text()) if res_path.exists() else {}
# Fixed subsample of training rows to score the fit on (scoring all of A each epoch is slow).
rngs = np.random.default_rng(5)

if "baseline" not in res:
    life = lambda b: b["obs"][:, 48].astype(float) - b["obs"][:, 72].astype(float)
    X = lambda b: np.stack([np.ones(len(b["real"])), life(b), np.abs(life(b))], 1)
    w, *_ = np.linalg.lstsq(X(A), A["real"], rcond=None)
    res["baseline"] = {"run_critic_B": score(base, B, {}), "run_critic_A": score(base, A, {}),
                       "life_B": ev(B["real"], X(B) @ w), "train_records": int(len(A["act"])), "heldout_records": int(len(B["act"]))}
    res_path.write_text(json.dumps(res, indent=1)); print("baseline", res["baseline"], flush=True)

for name, var in VARIANTS:
    if name in res:
        continue
    t0 = time.time()
    rows_all = np.flatnonzero(A["game"] < var["games"]) if var["games"] else np.arange(len(A["act"]))
    fit_rows = np.sort(np.random.default_rng(6).choice(rows_all, min(len(rows_all), 100_000), replace=False))
    m = make(var)
    params = [p for p in m.parameters() if p.requires_grad]
    lr = var.get("lr", 3e-4)
    if "trunk_lr" in var:
        head = [p for n, p in m.named_parameters() if n.startswith(HEADS)]
        trunk = [p for n, p in m.named_parameters() if not n.startswith(HEADS)]
        opt = torch.optim.Adam([{"params": head, "lr": lr}, {"params": trunk, "lr": var["trunk_lr"]}])
    else:
        opt = torch.optim.Adam(params, lr=lr)
    tS = torch.from_numpy(A["score_rel"]).to(dev)
    rng = np.random.default_rng(0)
    curve = [{"epoch": 0, "fit": score(m, A, var, fit_rows), "hold": score(m, B, var)}]
    print(name, curve[-1], flush=True)
    for ep in range(1, EPOCHS + 1):
        m.train(); perm = rng.permutation(rows_all)
        for i in range(0, len(perm), 4096):
            r = perm[i:i + 4096]; v, c = forward(m, A, r, var, rng, train=True)
            loss = ((c - tS[r]) ** 2).mean() + 0.5 * ((v - tS[r]) ** 2).mean()
            opt.zero_grad(); loss.backward(); torch.nn.utils.clip_grad_norm_(params, 1.0); opt.step()
        curve.append({"epoch": ep, "fit": score(m, A, var, fit_rows), "hold": score(m, B, var)})
        print(name, curve[-1], f"{time.time() - t0:.0f}s", flush=True)
    res[name] = {"var": {k: list(v) if isinstance(v, tuple) else v for k, v in var.items()}, "rows": int(len(rows_all)),
                 "curve": curve, "best_hold": max(c["hold"] for c in curve[1:]), "secs": round(time.time() - t0)}
    res_path.write_text(json.dumps(res, indent=1))
print("wrote", res_path)
