#!/usr/bin/env python3
"""PPO self-play on our engine (reports/Self play setups for board games.md, P2).

    ppo.py --run NAME [--games 1000] [--iters 100000] [--width 256] [--blocks 6]
           [--lr 3e-4] [--lr-final X --anneal-start I --anneal-iters N] [--epochs 3] [--minibatch 4096] [--clip 0.2]
           [--ent 0.01] [--vcoef 1.0] [--gae 0.95] [--past-prob 0.2]
           [--eval-every 25] [--eval-pairs 50] [--device mps] [--threads 12]
           [--players 2] [--sets core] [--eval-baseline SPEC]

Pure self-play. Each iteration:
  1. export the current net (nets/iNNNNN.safetensors);
  2. ppo_collect plays --games games by sampling the policy (no search), every
     seat this net, except that with --past-prob a game seats a past net
     (nets saved every 10 iterations) in one seat, not recorded;
  3. PPO update on those records: clipped policy loss on the action taken
     (old log-probs = the collecting net, computed before the update), an
     entropy bonus, and the score head (final score / 100 per seat, MSE) as
     the critic. Advantages: GAE over each seat's own decisions, reward = final
     margin / 100 at its last decision, V = predicted margin (score head).
     Margin = the seat's score minus the mean of the other seats' (2 players:
     the plain difference). The value head is also trained (cross-entropy to
     softmax over seats of score/25; 2 players: sigmoid(margin/25)) so the net
     can still drive a search later.
  4. every --eval-every iterations, in the background: 2 players: xarena, the
     argmax policy vs bmboucher's net (benchmark only, never training data);
     more players: arena, the argmax policy in one seat vs --eval-baseline in
     the others (centred score, seats rotated).
  5. more than 2 players: each iteration's bird log (ppo_collect birds-*.jsonl,
     per-seat dealt/kept/drawn/played birds and scores) is kept, gzipped, in
     birdlog/ for bird rankings (tools/bird_value.py).

Everything lives in data/runs/NAME/ (data/ is data.nosync). The state
(model, optimizer, iteration, RNG) is saved atomically after each iteration
as state.pt; rerunning the same command resumes. Ctrl-C once: stop after the
current iteration; twice: exit now (the last saved iteration is kept).
Each iteration's games are deleted once its update is saved (~700 MB raw).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import WingspanNet  # noqa: E402
from replay import Window, load_schema  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
STOP = {"n": 0}
CHILD = {"p": None}


def on_signal(sig, frame):
    STOP["n"] += 1
    if STOP["n"] >= 2:
        if CHILD["p"] is not None:
            CHILD["p"].kill()
        os._exit(130)


def say(msg: str, log: Path | None = None):
    line = f"{time.strftime('%F %T')}  {msg}"
    print(line, flush=True)
    if log:
        with open(log, "a") as f:
            f.write(line + "\n")


def atomic_torch_save(obj, path: Path):
    tmp = path.with_name(path.name + ".tmp")
    torch.save(obj, tmp)
    with open(tmp, "rb") as f:
        os.fsync(f.fileno())
    os.replace(tmp, path)


def export_python() -> str:
    """An interpreter with safetensors (as tools/ladder.py find_python)."""
    for c in (os.environ.get("WINGSPAN_PYTHON"), str(ROOT / "train" / ".venv" / "bin" / "python"),
              str(ROOT.parent / "rs" / "train" / ".venv" / "bin" / "python"), sys.executable):
        if c and Path(c).is_file() and subprocess.run([c, "-c", "import safetensors"], capture_output=True).returncode == 0:
            return c
    raise RuntimeError("no python with safetensors (set WINGSPAN_PYTHON)")


def export(model, schema, step: int, out: Path, note: str):
    ck = out.with_suffix(".pt")
    atomic_torch_save({"model": {k: v.detach().cpu() for k, v in model.state_dict().items()},
                       "arch": {"width": model.width, "blocks": model.n_blocks, "head": model.head},
                       "step": step, "schema": schema}, ck)
    r = subprocess.run([export_python(), str(ROOT / "train" / "export.py"), str(ck), str(out), "--note", note],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"export failed: {r.stderr}")


def load_iter(d: Path):
    """Every record of one iteration's games, as arrays, plus per-record
    trajectory bookkeeping (game uid, mover seat, order)."""
    win = Window([d], 1 << 62)
    idx = np.arange(win.n)
    parts = []
    for i in range(0, len(idx), 16384):
        rows = win.rows(idx[i:i + 16384])
        b = win.parse(rows)
        b["mover"] = rows[:, 21].astype(np.int64)
        parts.append(b)
    out = {}
    for k in ("dense", "cards", "pol_id", "pol_n", "pol_mask", "score", "uid", "ply", "mover", "n_players", "root_value"):
        out[k] = np.concatenate([p[k] for p in parts])
    return out


def margin(score: np.ndarray, n_players: np.ndarray) -> np.ndarray:
    """Relative-seat scores (mover = 0) -> mover's score minus the mean of the
    other present seats (2 players: score[0] - score[1])."""
    present = np.arange(score.shape[1])[None, :] < n_players[:, None]
    others = (score * present).sum(1) - score[:, 0]
    return score[:, 0] - others / np.maximum(n_players - 1, 1)


def gae(b: dict, v_margin: np.ndarray, lam: float):
    """Per seat's own decision sequence in each game: reward = final margin /
    100 at its last decision. Returns (advantages, returns)."""
    real = margin(b["score"], b["n_players"]) / 100.0
    order = np.lexsort((b["ply"], b["mover"], b["uid"]))
    adv = np.zeros(len(real), dtype=np.float32)
    key = np.stack([b["uid"][order].astype(np.float64), b["mover"][order]], axis=1)
    start = 0
    n = len(order)
    while start < n:
        end = start + 1
        while end < n and key[end, 0] == key[start, 0] and key[end, 1] == key[start, 1]:
            end += 1
        ids = order[start:end]
        last = 0.0
        for j in range(len(ids) - 1, -1, -1):
            i = ids[j]
            nxt = real[i] if j == len(ids) - 1 else v_margin[ids[j + 1]]
            delta = nxt - v_margin[i]
            last = delta + lam * last
            adv[i] = last
        start = end
    return adv, adv + v_margin


def run_eval(run_dir: Path, it: int, net: Path, pairs: int, log: Path, cfg: dict | None = None):
    """xarena: argmax policy vs their net, detached (benchmark only); more
    than 2 players: arena vs cfg["eval_baseline"]."""
    out = run_dir / "eval" / f"i{it:05d}.jsonl"
    if out.with_suffix(".summary.json").exists():
        return
    out.parent.mkdir(exist_ok=True)
    if cfg and cfg.get("players", 2) > 2:
        cmd = [str(run_dir / "bin" / "arena"), "--candidate", f"policy:{net},blas=1", "--baseline", cfg["eval_baseline"],
               "--blocks", str(pairs), "--players", str(cfg["players"]), "--sets", cfg.get("sets", "core"),
               "--threads", "2", "--beta", "1", "--temp", "25", "--out", str(out)]
        with open(run_dir / "eval" / "arena.log", "a") as f:
            subprocess.Popen(cmd, cwd=ROOT, stdout=f, stderr=f, start_new_session=True)
        say(f"eval i{it:05d}: arena started ({pairs} blocks)", log)
        return
    xb = run_dir / "bin" / "xarena"
    cmd = [str(xb), "--ours", f"policy:{net},blas=1", "--theirs", "net", "--pairs", str(pairs), "--threads", "2",
           "--beta", "1", "--temp", "25", "--out", str(out)]
    with open(run_dir / "eval" / "xarena.log", "a") as f:
        subprocess.Popen(cmd, cwd=ROOT, stdout=f, stderr=f, start_new_session=True)
    say(f"eval i{it:05d}: xarena started ({pairs} pairs)", log)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True)
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--iters", type=int, default=100000)
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=6)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--lr-final", type=float, default=None,
                    help="anneal lr linearly to this value (default: no annealing)")
    ap.add_argument("--anneal-start", type=int, default=None, help="iteration where annealing starts (default 0)")
    ap.add_argument("--anneal-iters", type=int, default=None, help="iterations from --lr to --lr-final")
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--minibatch", type=int, default=4096)
    ap.add_argument("--clip", type=float, default=0.2)
    ap.add_argument("--ent", type=float, default=0.01)
    ap.add_argument("--vcoef", type=float, default=1.0)
    ap.add_argument("--uvcoef", type=float, default=0.5, help="value head (sigmoid(margin/25) CE) weight")
    ap.add_argument("--gae", type=float, default=0.95)
    ap.add_argument("--past-prob", type=float, default=0.2)
    ap.add_argument("--eval-every", type=int, default=25)
    ap.add_argument("--eval-pairs", type=int, default=50)
    ap.add_argument("--device", default="mps")
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--players", type=int, default=2)
    ap.add_argument("--sets", default="core")
    ap.add_argument("--eval-baseline", default=None,
                    help="arena baseline SPEC for the eval when --players > 2")
    ap.add_argument("--schema-from", default="data/runs/c4a/replay/g0007",
                    help="a replay dir from this build, for the record schema of a new run")
    a = ap.parse_args()
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)

    run_dir = ROOT / "data" / "runs" / a.run
    (run_dir / "nets").mkdir(parents=True, exist_ok=True)
    (run_dir / "iters").mkdir(exist_ok=True)
    log = run_dir / "ppo.log"
    (run_dir / "ppo.pid").write_text(str(os.getpid()))
    cfg_path = run_dir / "config.json"
    if cfg_path.exists():
        cfg = json.loads(cfg_path.read_text())
        # The lr schedule may be set or changed on resume; the change is recorded.
        ch = {k: v for k, v in (("lr_final", a.lr_final), ("anneal_start", a.anneal_start),
                                 ("anneal_iters", a.anneal_iters)) if v is not None and cfg.get(k) != v}
        if ch:
            cfg.update(ch)
            cfg.setdefault("changes", []).append({"when": time.strftime("%Y-%m-%d %H:%M:%S"), **ch})
            cfg_path.write_text(json.dumps(cfg, indent=1) + "\n")
    else:
        cfg = {"kind": "ppo", **vars(a)}
        cfg_path.write_text(json.dumps(cfg, indent=1) + "\n")
    # The pinned binaries (like ladder's): a rebuild elsewhere cannot change this run.
    (run_dir / "bin").mkdir(exist_ok=True)
    for b in ("ppo_collect", "xarena", "arena"):
        if not (run_dir / "bin" / b).exists():
            shutil.copy2(ROOT / "target-plan" / "release" / b, run_dir / "bin" / b)
    dev = torch.device(a.device)

    # The record schema of this build: any replay dir written by it (the
    # encoder geometry is checked again when the first iteration is read).
    schema_dir = run_dir / "schema"
    if not (schema_dir / "schema.json").exists():
        schema_dir.mkdir(exist_ok=True)
        shutil.copy2(ROOT / a.schema_from / "schema.json", schema_dir / "schema.json")
    schema = load_schema(schema_dir)

    st_path = run_dir / "state.pt"
    if st_path.exists():
        st = torch.load(st_path, weights_only=False, map_location="cpu")
        schema = st["schema"]
        model = WingspanNet(schema, **st["arch"])
        model.load_state_dict(st["model"])
        model.to(dev)
        opt = torch.optim.Adam(model.parameters(), lr=cfg["lr"])
        opt.load_state_dict(st["opt"])
        it = st["iter"]
        rng = np.random.default_rng()
        rng.bit_generator.state = st["rng"]
        torch.set_rng_state(st["torch_rng"])
        say(f"resumed {a.run} at iteration {it}", log)
    else:
        torch.manual_seed(cfg["seed"])
        model = WingspanNet(schema, width=cfg["width"], blocks=cfg["blocks"]).to(dev)
        opt = torch.optim.Adam(model.parameters(), lr=cfg["lr"])
        it = 0
        rng = np.random.default_rng(cfg["seed"])
        say(f"new run {a.run}: {json.dumps(cfg)}", log)

    def lr_at(i):
        if cfg.get("lr_final") is None or not cfg.get("anneal_iters"):
            return cfg["lr"]
        f = min(1.0, max(0.0, (i - (cfg.get("anneal_start") or 0)) / cfg["anneal_iters"]))
        return cfg["lr"] + f * (cfg["lr_final"] - cfg["lr"])

    while it < a.iters and STOP["n"] == 0:
        t0 = time.time()
        for g in opt.param_groups:
            g["lr"] = lr_at(it)
        net = run_dir / "nets" / f"i{it:05d}.safetensors"
        if not net.exists():
            export(model.cpu(), schema, it, net, f"ppo {a.run} iteration {it}")
            model.to(dev)
        # Past nets: every 10th iteration's.
        pool = sorted(p for p in (run_dir / "nets").glob("i*.safetensors")
                      if int(p.stem[1:]) % 10 == 0 and int(p.stem[1:]) < it)
        d = run_dir / "iters" / f"i{it:05d}"
        if d.exists() and not (d / "done").exists():
            shutil.rmtree(d)
        if not d.exists():
            cmd = [str(run_dir / "bin" / "ppo_collect"), "--net", str(net), "--out", str(d), "--games", str(cfg["games"]),
                   "--threads", str(a.threads), "--seed", str(cfg["seed"] * 1_000_003 + it),
                   "--players", str(cfg.get("players", 2)), "--sets", cfg.get("sets", "core")]
            if pool and cfg["past_prob"] > 0:
                cmd += ["--past", str(pool[int(rng.integers(len(pool)))]), "--past-prob", str(cfg["past_prob"])]
            CHILD["p"] = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            _, err = CHILD["p"].communicate()
            rc = CHILD["p"].returncode
            CHILD["p"] = None
            if rc != 0 or not (d / "done").exists():
                if STOP["n"]:
                    break
                raise RuntimeError(f"ppo_collect failed ({rc}): {err[-2000:]}")
        coll = json.loads((d / "done").read_text())
        t1 = time.time()
        b = load_iter(d)
        n = len(b["uid"])
        dense = torch.from_numpy(b["dense"])
        cards = torch.from_numpy(b["cards"])
        pid = torch.from_numpy(b["pol_id"])
        pmask = torch.from_numpy(b["pol_mask"])
        act = torch.from_numpy(np.argmax(b["pol_n"], axis=1))
        seats = np.arange(5)[None, :] < b["n_players"][:, None]
        real_m = margin(b["score"], b["n_players"])

        def fwd(sl):
            lg, vl, sp = model(dense[sl].to(dev), cards[sl].to(dev))
            lg = torch.gather(lg, 1, pid[sl].to(dev)).masked_fill(~pmask[sl].to(dev), -1e9)
            return F.log_softmax(lg, dim=1), vl, sp

        # Old log-probs and values (the collecting net = these weights).
        model.eval()
        old_lp = np.zeros(n, dtype=np.float32)
        v_m = np.zeros(n, dtype=np.float32)
        with torch.no_grad():
            for i in range(0, n, 8192):
                sl = slice(i, i + 8192)
                lp, _, sp = fwd(sl)
                old_lp[sl] = lp.gather(1, act[sl].to(dev)[:, None])[:, 0].cpu().numpy()
                v_m[sl] = margin(sp.cpu().numpy(), b["n_players"][sl])
        adv, ret = gae(b, v_m, cfg["gae"])
        ev = 1.0 - np.var(ret - v_m) / max(np.var(ret), 1e-9)
        advn = (adv - adv.mean()) / (adv.std() + 1e-8)
        t_adv = torch.from_numpy(advn.astype(np.float32))
        t_old = torch.from_numpy(old_lp)
        t_score = torch.from_numpy((b["score"] / 100.0).astype(np.float32))
        t_seats = torch.from_numpy(seats)
        # Value-head target: softmax over present seats of score/25 (2 players:
        # sigmoid(margin/25) on seat 0).
        z = np.where(seats, b["score"] / 25.0, -np.inf)
        z = np.exp(z - z.max(1, keepdims=True))
        t_u = torch.from_numpy((z / z.sum(1, keepdims=True)).astype(np.float32))

        model.train()
        stats = {"pl": 0.0, "ent": 0.0, "vl": 0.0, "kl": 0.0, "clip": 0.0, "k": 0}
        for ep in range(cfg["epochs"]):
            perm = torch.from_numpy(rng.permutation(n))
            for i in range(0, n, cfg["minibatch"]):
                sl = perm[i:i + cfg["minibatch"]]
                lp, vl, sp = fwd(sl)
                a_ = act[sl].to(dev)
                new = lp.gather(1, a_[:, None])[:, 0]
                ratio = torch.exp(new - t_old[sl].to(dev))
                A = t_adv[sl].to(dev)
                pl = -torch.min(ratio * A, ratio.clamp(1 - cfg["clip"], 1 + cfg["clip"]) * A).mean()
                p = lp.exp()
                ent = -(p * lp.masked_fill(~pmask[sl].to(dev), 0)).sum(1).mean()
                ss = t_seats[sl].to(dev)
                vloss = (((sp - t_score[sl].to(dev)) ** 2) * ss).sum() / ss.sum()
                u = t_u[sl].to(dev)
                lv = F.log_softmax(vl.masked_fill(~ss, -1e9), dim=1)
                uloss = -(u * lv.masked_fill(~ss, 0)).sum(1).mean()
                loss = pl - cfg["ent"] * ent + cfg["vcoef"] * vloss * 100.0 + cfg["uvcoef"] * uloss
                opt.zero_grad(set_to_none=True)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
                opt.step()
                with torch.no_grad():
                    stats["pl"] += pl.item(); stats["ent"] += ent.item(); stats["vl"] += vloss.item()
                    stats["kl"] += (t_old[sl].to(dev) - new).mean().item()
                    stats["clip"] += ((ratio - 1).abs() > cfg["clip"]).float().mean().item()
                    stats["k"] += 1
        k = max(1, stats.pop("k"))
        stats = {kk: v / k for kk, v in stats.items()}
        it += 1
        atomic_torch_save({"model": {kk: v.detach().cpu() for kk, v in model.state_dict().items()},
                           "arch": {"width": model.width, "blocks": model.n_blocks, "head": model.head},
                           "opt": opt.state_dict(), "iter": it, "schema": schema,
                           "rng": rng.bit_generator.state, "torch_rng": torch.get_rng_state()}, st_path)
        # Mean policy entropy normalised by ln(legal) (comparable with the MCTS runs' diagnostics).
        nl = b["pol_mask"].sum(1)
        row = {"iter": it, "games": coll["games"], "records": n, "dec_per_game": n / max(1, coll["games"]),
               "mean_score": float(b["score"][:, 0].mean()), "abs_margin": float(np.abs(real_m).mean()),
               "value_ev": float(ev), "ent_norm_hint": float(stats["ent"] / max(1e-9, np.log(np.maximum(nl, 2)).mean())),
               "lr": lr_at(it - 1), "collect_s": round(t1 - t0, 1), "update_s": round(time.time() - t1, 1),
               **{kk: round(v, 5) for kk, v in stats.items()}}
        with open(run_dir / "log.jsonl", "a") as f:
            f.write(json.dumps(row) + "\n")
        if cfg.get("players", 2) > 2:
            import gzip
            (run_dir / "birdlog").mkdir(exist_ok=True)
            bl = run_dir / "birdlog" / f"i{it - 1:05d}.jsonl.gz"
            with gzip.open(bl.with_name(bl.name + ".tmp"), "wt") as f:
                for bf in sorted(d.glob("birds-*.jsonl")):
                    f.write(bf.read_text())
            os.replace(bl.with_name(bl.name + ".tmp"), bl)
        shutil.rmtree(d)
        if it % 10 == 0 or it == 1:
            say(f"i{it:05d} score {row['mean_score']:.1f} ent {stats['ent']:.3f} kl {stats['kl']:.4f} clip {stats['clip']:.3f} "
                f"ev {ev:.2f} {row['collect_s']}+{row['update_s']}s", log)
        if it % cfg["eval_every"] == 0:
            enet = run_dir / "nets" / f"i{it:05d}.safetensors"
            export(model.cpu(), schema, it, enet, f"ppo {a.run} iteration {it}")
            model.to(dev)
            run_eval(run_dir, it, enet, cfg["eval_pairs"], log, cfg)
        # Keep only every 10th net (the past pool) and the eval nets.
        old = run_dir / "nets" / f"i{it - 1:05d}.safetensors"
        if (it - 1) % 10 != 0 and (it - 1) % cfg["eval_every"] != 0:
            for pth in (old, old.with_suffix(".pt")):
                if pth.exists():
                    pth.unlink()
    say(f"stopped at iteration {it}", log)


if __name__ == "__main__":
    main()
