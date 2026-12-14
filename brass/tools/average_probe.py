#!/usr/bin/env python3
"""Is noise what stops the net from learning the search's moves?

1. Collect --games games of 4p-b i2603 self-play (moves sampled from the net)
   with a share --frac of the turn decisions searched. The same games and
   positions are searched --reps times with different search seeds.
2. Report how repeatable one search is, and the average of several.
3. From i2603, train copies on the first games (3 epochs, KL to the start net
   on every row without a target):
     self       search 1's confident rows, label = the move the net sampled (control)
     once       search 1's confident rows, label = search 1's best move
     avg-same   the same rows, label = the averaged searches' best move
                (so once vs avg-same differs only in label noise)
     avg        rows where the average puts >= --aconf on one move, that move
     soft1      every searched row, search 1's whole distribution
     soft8      every searched row, the averaged distribution
4. On held-out games (the last quarter), and on as many training games, with
   the averaged searches as the reference:
     dep    where the average departs from the start net's top move (>= --aconf):
            share of those where the net now plays the average's move
     away   where it agrees with the start net: share where the net now doesn't
     ce     cross-entropy to the averaged distribution, all searched rows
     kl     drift from the start net on rows that weren't searched
5. Each net, 1 vs 3 x 4p-b i2603 and 1 vs 3 x 4p-a, in the arena.

Finished searches, nets and matches are kept in --out and skipped on a rerun.
SIGTERM / Ctrl-C loses at most one search pass or one training run. Started
with any Python but the training venv's, it waits for the --wait service to
stop, then runs itself with the training venv.
"""
import argparse, json, resource, shutil, signal, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = str(ROOT / "brass/ai/target/release/brass-sp")
INITS = ROOT / "brass/data.nosync/inits"
START = INITS / "4p-b-i2603.safetensors"
ARMS = ("self", "once", "avg-same", "avg", "soft1", "soft8")
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--games", type=int, default=2000)
ap.add_argument("--chunk", type=int, default=200)
ap.add_argument("--reps", type=int, default=8)
ap.add_argument("--sims", type=int, default=64)
ap.add_argument("--frac", type=float, default=0.2)
ap.add_argument("--conf", type=float, default=0.9, help="search 1's confident rows")
ap.add_argument("--aconf", type=float, default=0.7, help="the average's confident rows")
ap.add_argument("--lr", type=float, default=1e-4)
ap.add_argument("--epochs", type=int, default=3)
ap.add_argument("--deals", type=int, default=4000)
ap.add_argument("--wait", default="", help="launchd service to wait for")
ap.add_argument("--out", default="brass/data.nosync/bench/average-probe")
a = ap.parse_args()


def say(s):
    print(f"{time.strftime('%F %T')}  {s}", flush=True)


def stop(sig, frame):
    say("stopped; rerun to go on from here")
    sys.exit(0)


signal.signal(signal.SIGTERM, stop)
signal.signal(signal.SIGINT, stop)

# Always hand over to the training venv. Don't test for torch instead: launchd's
# python3.12 has its own (2.5), so that test skipped --wait on 2026-12-13.
if Path(sys.prefix).resolve() != (ROOT / "rs/train/.venv").resolve():
    def running(name):
        r = subprocess.run([sys.executable, "selfplay/tools/service.py", "status", name], cwd=ROOT, capture_output=True, text=True)
        return ": running" in r.stdout
    if a.wait:
        say(f"waiting for {a.wait}")
        while running(a.wait):
            time.sleep(60)
    child = subprocess.Popen([str(ROOT / "rs/train/.venv/bin/python"), __file__, *sys.argv[1:]], cwd=ROOT)

    def forward(sig, frame):
        child.send_signal(signal.SIGTERM)
    signal.signal(signal.SIGTERM, forward)
    signal.signal(signal.SIGINT, forward)
    sys.exit(child.wait())

import numpy as np  # noqa: E402
import torch  # noqa: E402
import torch.nn.functional as F  # noqa: E402

sys.path.insert(0, str(ROOT / "selfplay/train"))
from model import Net, export  # noqa: E402
from ppo import init_weights  # noqa: E402
from shards import Ragged, concat_iterations, load_iteration  # noqa: E402

# launchd's default limit (256 open files) is too low for collect's shards.
soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
want = 8192 if hard == resource.RLIM_INFINITY else min(8192, hard)
if soft < want:
    resource.setrlimit(resource.RLIMIT_NOFILE, (want, hard))
out = ROOT / a.out
out.mkdir(parents=True, exist_ok=True)
cfg = {k: getattr(a, k) for k in ("games", "chunk", "reps", "sims", "frac", "conf", "aconf", "lr", "epochs")}
cf = out / "config.json"
if cf.exists():
    assert json.loads(cf.read_text()) == cfg, f"{out} was started with other settings: {cf.read_text()}"
else:
    cf.write_text(json.dumps(cfg))


def run_bin(args):
    p = subprocess.run([BIN, *args], capture_output=True, text=True)
    if p.returncode == -signal.SIGTERM:
        stop(None, None)  # a stop that reached the child first
    if p.returncode:
        raise RuntimeError(f"{args[0]} failed ({p.returncode}): {p.stderr[-800:]}")
    return p.stdout


# 1. Collect. Repeat 1 keeps the games; the others only their targets.
spec = json.loads(run_bin(["spec"]))
n_chunks = a.games // a.chunk
assert n_chunks * a.chunk == a.games and a.games % 4 == 0
parts, reps, did, t_start = [], [], 0, time.time()
todo = sum(not (out / f"c{c:02d}-r{r}.npy").exists() for c in range(n_chunks) for r in range(1, a.reps + 1))
for c in range(n_chunks):
    ref, tg = None, []
    d1 = out / f"c{c:02d}-r1"
    for r in range(1, a.reps + 1):
        f, d = out / f"c{c:02d}-r{r}.npy", out / f"c{c:02d}-r{r}"
        new = not f.exists()
        if new:
            if not (d / "done").exists():
                if d.exists():
                    shutil.rmtree(d)
                run_bin(["collect", "--net", str(START), "--out", str(d), "--games", str(a.chunk), "--players", "4", "--threads", "12",
                         "--seed", str(8800 + c), "--search", f"sims={a.sims},k=4,turns=10,play=net,frac={a.frac},seed={r}"])
            b = load_iteration(d, spec)
        if ref is None:
            ref = b if new else load_iteration(d1, spec)
        if new:
            for k in ("legal", "act", "hastgt"):
                assert np.array_equal(b[k], ref[k]), f"{d.name}: different games ({k})"
            tmp = f.with_suffix(".tmp.npy")
            np.save(tmp, b["target"].astype(np.float32))
            tmp.rename(f)
            if r > 1:
                shutil.rmtree(d)
            did += 1
            say(f"search pass {did}/{todo}  {did / todo:.0%}  (games {c * a.chunk}-{(c + 1) * a.chunk}, repeat {r})  eta {(time.time() - t_start) / did * (todo - did) / 60:.0f} min")
        tg.append(np.load(f))
    ref["game"] = ref["game"].astype(np.int64)
    parts.append(ref)
    reps.append(np.stack(tg))

gid = np.concatenate([p["game"] + i * a.chunk for i, p in enumerate(parts)])
b = concat_iterations(parts)
T = np.concatenate(reps, 1)  # repeats x flat legal moves
del parts, reps
n = len(b["act"])
legal = Ragged(b["legal"].astype(np.int64), b["nlegal"])
af = Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
off = legal.off[:-1]
has = b["hastgt"].astype(bool)
srch = np.nonzero(has)[0]


def top_of(flat):
    """Best legal index and its probability, per searched row (others 0)."""
    best, p = np.zeros(n, np.int64), np.zeros(n, np.float32)
    for i in srch:
        s = flat[off[i]:off[i] + b["nlegal"][i]]
        best[i] = s.argmax(); p[i] = s[best[i]]
    return best, p


mean = T.mean(0)
best1, p1 = top_of(T[0])
bestm, pm = top_of(mean)
dev = "mps" if torch.backends.mps.is_available() else "cpu"


def fwd(model, rows):
    ids_f, row, col, L = legal.take(rows)
    ids = np.zeros((len(rows), L), np.int64); ids[row, col] = ids_f
    mask = np.zeros((len(rows), L), bool); mask[row, col] = True
    z, *_ = model(torch.from_numpy(b["obs"][rows]).to(dev), None, torch.from_numpy(b["base"][rows]).to(dev))
    act = None
    if af is not None:
        act = tuple(torch.from_numpy(x).to(dev) for x in (af.take(rows)[0], row, col))
    mask = torch.from_numpy(mask).to(dev)
    return F.log_softmax(model.policy_logits(z, torch.from_numpy(ids).to(dev), mask, act), 1), mask, (row, col, L)


def padded(flat, rows, rcl):
    row, col, L = rcl
    c = b["nlegal"][rows]
    t = np.zeros((len(rows), L), np.float32)
    t[row, col] = flat[np.repeat(off[rows], c) + col]
    return torch.from_numpy(t).to(dev)


def fresh():
    sd, arch = init_weights(str(INITS / "4p-b-i2603.state.pt"))
    m = Net(spec, width=arch["width"], blocks=arch["blocks"], head=arch["head"], residual=arch["residual"]).to(dev)
    m.load_state_dict(sd, strict=False)
    return m


base = fresh().eval()
top0 = np.zeros(n, np.int64)
with torch.no_grad():
    for rows in np.array_split(srch, max(1, len(srch) // 4096)):
        top0[rows] = fwd(base, rows)[0].argmax(1).cpu().numpy()

# 2. Repeatability.
half = a.reps // 2
say(f"{a.games} games, {n} decisions, {len(srch)} searched {a.reps} times")


def repeat(name, x, y):
    (bx, px), (by, _) = x, y
    dep = has & (bx != top0)
    sure = dep & (px >= a.aconf)
    say(f"{name}: departs {dep[srch].mean():.1%}, the other agrees on {(bx == by)[dep].mean():.1%} of those; "
        f"sure (>= {a.aconf}) departures {sure[srch].mean():.1%}, agrees on {(bx == by)[sure].mean():.1%}")


repeat("one search vs another", (best1, p1), top_of(T[1]))
repeat(f"mean of {half} vs the other {half}", top_of(T[:half].mean(0)), top_of(T[half:].mean(0)))

# 3-4. Training and checks.
n_held = a.games // 4
train_games = a.games - n_held
sets = {"held-out": np.nonzero(gid >= train_games)[0], "training": np.nonzero(gid < n_held)[0]}
rows1, rowsm = has & (p1 >= a.conf), has & (pm >= a.aconf)
say(f"confident rows: search 1 {rows1.sum()}, average {rowsm.sum()}; label differs on {(best1 != bestm)[rows1].mean():.1%} of search 1's")


@torch.no_grad()
def check(m, which):
    dep, away, ce, kl = [], [], [], []
    for rows in np.array_split(sets[which], max(1, len(sets[which]) // 4096)):
        lp, mask, rcl = fwd(m, rows)
        lp0, *_ = fwd(base, rows)
        k = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1).cpu().numpy()
        c = -(padded(mean, rows, rcl) * lp.masked_fill(~mask, 0)).sum(1).cpu().numpy()
        now, u, s, t = lp.argmax(1).cpu().numpy(), rowsm[rows], bestm[rows], top0[rows]
        dep.append((now == s)[u & (s != t)]); away.append((now != s)[u & (s == t)])
        ce.append(c[has[rows]]); kl.append(k[~has[rows]])
    r = {k: float(np.concatenate(v).mean()) for k, v in (("dep", dep), ("away", away), ("ce", ce), ("kl", kl))}
    return {**r, "n_dep": sum(map(len, dep))}


res_f = out / "results.json"
res = json.loads(res_f.read_text()) if res_f.exists() else {}


def put(name, **kw):
    res.setdefault(name, {}).update(kw)
    tmp = res_f.with_suffix(".tmp")
    tmp.write_text(json.dumps(res, indent=1)); tmp.rename(res_f)


def line(r):
    return f"dep {r['dep']:.2%}  away {r['away']:.2%}  ce {r['ce']:.4f}  kl {r['kl']:.4f}  ({r['n_dep']} departures)"


def arena(net, name):
    for foil, fp in (("4p-b", START), ("4p-a", INITS / "league/4p-a-i2720.safetensors")):
        key = f"vs {foil}"
        if net == fp or key in res.get(name, {}):
            continue
        r = json.loads(run_bin(["arena", "--a", f"net:{net}", "--b", f"net:{fp}", "--deals", str(a.deals), "--players", "4",
                                "--threads", "12", "--seed", "31", "--quiet"]))
        put(name, **{key: [r["margin"], r["margin_ci95"]]})
        say(f"{name} vs 3 x {foil}: {r['margin']:+.2f} ± {r['margin_ci95']:.2f}")


put("start", **{w: check(base, w) for w in sets})
for w in sets:
    say(f"start, {w}: {line(res['start'][w])}")
arena(START, "start")
hard_t = {"self": (rows1, b["act"]), "once": (rows1, best1), "avg-same": (rows1, bestm), "avg": (rowsm, bestm)}
soft_t = {"soft1": T[0], "soft8": mean}
for arm in ARMS:
    net_f = out / f"{arm}.safetensors"
    if not net_f.exists():
        torch.manual_seed(0); rng = np.random.default_rng(0)
        m = fresh(); opt = torch.optim.Adam(m.parameters(), lr=a.lr)
        tr = np.nonzero(gid < train_games)[0]
        use = hard_t[arm][0] if arm in hard_t else has
        for ep in range(a.epochs):
            p = rng.permutation(tr)
            for i in range(0, len(p), 4096):
                rows = p[i:i + 4096]
                lp, mask, rcl = fwd(m, rows)
                with torch.no_grad():
                    lp0, *_ = fwd(base, rows)
                u = torch.from_numpy(use[rows]).to(dev)
                if arm in hard_t:
                    lab = torch.from_numpy(np.where(use[rows], hard_t[arm][1][rows], 0)).to(dev)
                    ce = -lp.gather(1, lab[:, None])[:, 0]
                else:
                    ce = -(padded(soft_t[arm], rows, rcl) * lp.masked_fill(~mask, 0)).sum(1)
                kl = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1)
                loss = torch.where(u, ce, kl).mean()
                opt.zero_grad(); loss.backward()
                torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step()
        put(arm, rows=int((use & (gid < train_games)).sum()), **{w: check(m, w) for w in sets})
        export(m, net_f)
        for w in sets:
            say(f"{arm}, {w}: {line(res[arm][w])}")
    arena(net_f, arm)

print(f"\n{'net':10s} {'copies, held-out':>17s} {'copies, training':>17s} {'leaves agreed':>14s} {'vs 3 x 4p-b':>15s} {'vs 3 x 4p-a':>15s}")
for k in ("start", *ARMS):
    r = res[k]
    ar = [f"{r[f][0]:+.2f} ± {r[f][1]:.2f}" if f in r else "-" for f in ("vs 4p-b", "vs 4p-a")]
    print(f"{k:10s} {r['held-out']['dep']:>17.1%} {r['training']['dep']:>17.1%} {r['held-out']['away']:>14.2%} {ar[0]:>15s} {ar[1]:>15s}", flush=True)
say("finished")
