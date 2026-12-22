#!/usr/bin/env python3
"""Expert iteration: rounds of "search with the current net, then train it a
little toward the search's moves".

Each round, from the current net:
1. Collect --games self-play games. Moves are sampled from the net; every
   turn decision is also searched (--search, see selfplay/src/search.rs).
2. Train --epochs on the last --window rounds' games, with a fresh Adam:
     policy  confident searched rows (best move >= --conf of the improved
             policy): cross-entropy to the search's best move;
             all other rows: KL to the anchor policy (--anchor round: the
             round's starting net; init: the --init net, so no drift adds up
             on rows the search says nothing about)
     values  public value head and critic to the final scores (the search
             uses the value head at its leaves, so it must follow the policy)
3. Arena: 1 seat of the new net vs 3 x each --foil.

log.jsonl has one line per round. Its data statistics are measured before
training on that round's fresh games, so they are held-out numbers:
  departs   share of confident rows where the search leaves the net's top move
  value_ev  1 - Var(score margin - predicted) / Var(score margin)

Why gentle rounds: see "Why distillation fails" in selfplay/LEAGUE.md.

Saved state: RUN/state.pt (model, arch, round; usable as ppo.py --init) and
RUN/nets/rNNN.safetensors. Collection is in chunks and evals are files, so a
restart repeats at most one chunk or one training step. SIGTERM / Ctrl-C
stops cleanly (exit 0); --hours counts from the run's first start.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

from model import Net, check_game, entity_table, export, replace_file
from shards import Ragged, concat_iterations, load_iteration

child: subprocess.Popen | None = None
stop_file: Path | None = None  # RUN/STOP (trainctl)


class Stop(Exception):
    pass


def on_signal(*_):
    if child is not None and child.poll() is None:
        child.terminate()
    raise Stop


def run_bin(cmd: list[str]) -> str:
    """Run a command; a stop signal also ends it."""
    global child
    child = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        o, e = child.communicate()
    except (Stop, KeyboardInterrupt):
        child.kill()
        child.wait()
        raise
    if child.returncode != 0 and stop_file is not None and stop_file.exists():
        raise Stop  # killed by a STOP "now"
    if child.returncode == -signal.SIGTERM:
        # `service.py stop` signals the child too, and it may die before our own signal arrives.
        raise Stop
    if child.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd[:2])} failed: {e[-500:]}")
    return o


def margin(x: np.ndarray, present: np.ndarray) -> np.ndarray:
    """Own score minus the mean of the others (relative seat 0 = own)."""
    p = present[:, 1:]
    return x[:, 0] - (x[:, 1:] * p).sum(1) / np.maximum(p.sum(1), 1)


class Data:
    def __init__(self, parts: list[dict], spec: dict, conf: float, dev: str):
        b = self.b = concat_iterations(parts)
        self.spec, self.dev, self.n = spec, dev, len(b["act"])
        self.legal = Ragged(b["legal"].astype(np.int64), b["nlegal"])
        self.af = Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
        self.sp = Ragged(b["sp"], b["nsp"]) if "sp" in b else None  # sparse entity ids (ids nets)
        self.hsp = Ragged(b["hsp"], b["nhsp"]) if "hsp" in b else None
        off, has = self.legal.off[:-1], b["hastgt"].astype(bool)
        self.best = np.zeros(self.n, np.int64)
        for i in np.nonzero(has)[0]:
            self.best[i] = b["target"][off[i]:off[i] + b["nlegal"][i]].argmax()
        self.use = has & (np.maximum.reduceat(b["target"], off) >= conf)
        self.present = np.arange(spec["max_players"])[None, :] < b["n"][:, None]

    def fwd(self, model: Net, rows: np.ndarray):
        """-> log-probs, legal mask, value, critic."""
        b, t = self.b, lambda x: torch.from_numpy(x).to(self.dev)
        ids_f, row, col, L = self.legal.take(rows)
        ids = np.zeros((len(rows), L), np.int64)
        ids[row, col] = ids_f
        mask = np.zeros((len(rows), L), bool)
        mask[row, col] = True
        def sparse(r):
            if r is None:
                return None
            vals, rr, _, _ = r.take(rows)
            return t(vals), t(rr)
        z, v, c, _ = model(t(b["obs"][rows]), t(b["hid"][rows]), t(b["base"][rows]), sparse(self.sp), sparse(self.hsp))
        act = None if self.af is None else (t(self.af.take(rows)[0]), t(row), t(col))
        mask = t(mask)
        return F.log_softmax(model.policy_logits(z, t(ids), mask, act), 1), mask, v, c

    @torch.no_grad()
    def stats(self, model: Net) -> dict:
        model.eval()
        hit, ce, ent, pred, par = [], [], [], [], [0.0]
        for rows in np.array_split(np.arange(self.n), self.n // 8192 + 1):
            lp, mask, v, _ = self.fwd(model, rows)
            # Parity: on rows the search left to the net, our log-prob of the
            # move must be what the collecting net recorded (same inputs).
            free = ~self.b["hastgt"][rows].astype(bool)
            if "logp" in self.b and free.any():
                mine = lp.gather(1, torch.from_numpy(self.b["act"][rows].astype(np.int64)).to(self.dev)[:, None])[:, 0].cpu().numpy()
                par.append(float(np.abs(mine - self.b["logp"][rows])[free].max()))
            u = self.use[rows]
            hit.append((lp.argmax(1).cpu().numpy() == self.best[rows])[u])
            ce.append(-lp.gather(1, torch.from_numpy(self.best[rows]).to(self.dev)[:, None])[:, 0].cpu().numpy()[u])
            ent.append(-(lp.exp() * lp.masked_fill(~mask, 0)).sum(1).cpu().numpy())
            pred.append(v.cpu().numpy())
        real = margin(self.b["score_rel"] / self.spec["score_scale"], self.present)
        err = real - margin(np.concatenate(pred), self.present)
        return {"departs": 1 - float(np.concatenate(hit).mean()), "ce": float(np.concatenate(ce).mean()),
                "ent": float(np.concatenate(ent).mean()), "value_ev": float(1 - err.var() / real.var()),
                "confident": float(self.use.sum() / max(1, self.b["hastgt"].sum())), "parity_max_abs": max(par)}


def train_round(model: Net, start: Net, d: Data, epochs: int, lr: float, minibatch: int, vcoef: float,
                rng: np.random.Generator) -> dict:
    opt = torch.optim.Adam(model.parameters(), lr=lr)
    score = d.b["score_rel"].astype(np.float32) / d.spec["score_scale"]
    tot, k = np.zeros(4), 0
    model.train()
    start.eval()
    for _ in range(epochs):
        p = rng.permutation(d.n)
        for i in range(0, d.n, minibatch):
            rows = p[i:i + minibatch]
            lp, mask, v, c = d.fwd(model, rows)
            with torch.no_grad():
                lp0 = d.fwd(start, rows)[0]
            u = torch.from_numpy(d.use[rows]).to(d.dev)
            ce = -lp.gather(1, torch.from_numpy(d.best[rows]).to(d.dev)[:, None])[:, 0]
            kl = (lp0.exp() * (lp0 - lp).masked_fill(~mask, 0)).sum(1)
            pm = torch.from_numpy(d.present[rows]).to(d.dev).float()
            t = torch.from_numpy(score[rows]).to(d.dev)
            vl, cl = (((v - t) ** 2) * pm).sum() / pm.sum(), (((c - t) ** 2) * pm).sum() / pm.sum()
            loss = torch.where(u, ce, kl).mean() + vcoef * (vl + cl)
            if not torch.isfinite(loss):
                raise RuntimeError("non-finite loss")
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step()
            with torch.no_grad():
                tot += [(ce * u).sum().item() / max(1, int(u.sum())), (kl * ~u).sum().item() / max(1, int((~u).sum())), vl.item(), cl.item()]
            k += 1
    model.eval()
    return dict(zip(("train_ce", "kl", "vl", "cl"), (tot / k).tolist()))


ENT_ROWS = None  # the game's entity table (games that have one, e.g. MTG cards)


def build(spec: dict, st: dict, dev: str) -> Net:
    a = st["arch"]
    m = Net(spec, **a)  # the whole arch (ids, dense critic, ...)
    m.load_state_dict(st["model"])
    if ENT_ROWS is not None:  # same order as ppo.py
        m.set_entities(ENT_ROWS)
    return m.to(dev).eval()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--run", type=Path, required=True)
    ap.add_argument("--bin", required=True)
    ap.add_argument("--init", required=True, help="state.pt to start from (this game's: a state for another card list is refused)")
    ap.add_argument("--init-game", default=None, metavar="NAME", help="the game --init was trained on, if the file doesn't say")
    ap.add_argument("--foil", action="append", default=[], help="NAME=NET.safetensors, repeatable")
    ap.add_argument("--players", type=int, default=4)
    ap.add_argument("--games", type=int, default=400)
    ap.add_argument("--chunk", type=int, default=100)
    ap.add_argument("--search", default="sims=64,k=4,turns=10")
    ap.add_argument("--conf", type=float, default=0.9)
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--lr", type=float, default=1e-4)
    ap.add_argument("--minibatch", type=int, default=4096)
    ap.add_argument("--window", type=int, default=1, help="train on this many rounds of games (this one and older)")
    ap.add_argument("--anchor", choices=("round", "init"), default="round", help="KL anchor for rows without a confident target")
    ap.add_argument("--vcoef", type=float, default=0.5)
    ap.add_argument("--deals", type=int, default=2000)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--rounds", type=int, default=1000)
    ap.add_argument("--hours", type=float, default=8)
    ap.add_argument("--device", default="cuda" if torch.cuda.is_available() else "mps" if torch.backends.mps.is_available() else "cpu")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, on_signal)
    # launchd's default limit (256 open files) is too low for collect's shards.
    if os.name != "nt":
        import resource
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        want = 8192 if hard == resource.RLIM_INFINITY else min(8192, hard)
        if soft < want:
            resource.setrlimit(resource.RLIMIT_NOFILE, (want, hard))
    run = a.run
    for s in ("nets", "eval", "data"):
        (run / s).mkdir(parents=True, exist_ok=True)
    pinned = run / ("bin.exe" if os.name == "nt" else "bin")
    if not pinned.exists():
        src = a.bin if Path(a.bin).exists() or os.name != "nt" else a.bin + ".exe"
        shutil.copy2(src, run / "bin.tmp")
        os.replace(run / "bin.tmp", pinned)
    pinned = str(pinned)
    spec = json.loads(run_bin([pinned, "spec"]))
    global ENT_ROWS
    ENT_ROWS = entity_table(pinned, run / "entities.f32", spec)
    state_f = run / "state.pt"
    if not state_f.exists():
        check_game(a.init, spec["game"], a.init_game)
    meta_f = run / "expert.json"  # not config.json: that is trainctl's job config
    if not meta_f.exists():
        meta_f.write_text(json.dumps({**{k: str(v) if isinstance(v, Path) else v for k, v in vars(a).items()}, "first_start": time.time()}, indent=1))
    deadline = json.loads(meta_f.read_text())["first_start"] + a.hours * 3600
    st = torch.load(state_f if state_f.exists() else a.init, weights_only=False, map_location="cpu")
    r = st["round"] if state_f.exists() else 0
    model = build(spec, st, a.device)
    anchor = build(spec, torch.load(a.init, weights_only=False, map_location="cpu"), a.device) if a.anchor == "init" else None
    say = lambda s: print(f"{time.strftime('%F %T')}  {s}", flush=True)
    # trainctl job protocol: RUN/ppo.pid, RUN/status.json, RUN/STOP ("now": kill
    # the running collect at once; anything else: stop at the next chunk).
    (run / "ppo.pid").write_text(str(os.getpid()))
    global stop_file
    stop_f = stop_file = run / "STOP"

    def status(note: str):
        st = {"run": run.name, "iter": r, "iters": a.rounds, "updated": time.strftime("%F %T"), "note": note}
        (run / "status.json.tmp").write_text(json.dumps(st)); replace_file(run / "status.json.tmp", run / "status.json")

    def watch():
        while True:
            time.sleep(2)
            if stop_f.exists() and "now" in stop_f.read_text() and child is not None and child.poll() is None:
                child.kill()
    threading.Thread(target=watch, daemon=True).start()
    say(f"{run.name}: round {r}, until {time.strftime('%F %T', time.localtime(deadline))}")

    def save(net: Path, f):
        tmp = net.with_name(net.name + ".tmp")
        f(tmp)
        os.replace(tmp, net)

    def evaluate(k: int):
        line = []
        for spec_ in a.foil:
            name, foil = spec_.split("=", 1)
            f = run / "eval" / f"r{k:03d}-vs-{name}.json"
            if not f.exists():
                o = run_bin([pinned, "arena", "--a", f"net:{run}/nets/r{k:03d}.safetensors", "--b", f"net:{foil}", "--deals", str(a.deals),
                             "--players", str(a.players), "--threads", str(a.threads), "--seed", "31", "--quiet"])
                save(f, lambda t: t.write_text(o))
            e = json.loads(f.read_text())
            line.append(f"vs {name} {e['margin']:+.2f} ± {e['margin_ci95']:.2f}")
        say(f"round {k:3d}  " + "  ".join(line))

    try:
        if not (run / "nets/r000.safetensors").exists():
            export(model, run / "nets/r000.safetensors", run.name, 0)
        evaluate(r)
        while r < a.rounds and time.time() < deadline:
            t0, net, parts = time.time(), run / "nets" / f"r{r:03d}.safetensors", []
            for c in range(a.games // a.chunk):
                if stop_f.exists():
                    raise Stop
                status(f"round {r + 1}: collect {c + 1}/{a.games // a.chunk}")
                d = run / "data" / f"r{r:03d}-{c:02d}"
                if not (d / "done").exists():
                    shutil.rmtree(d, ignore_errors=True)
                    run_bin([pinned, "collect", "--net", str(net), "--out", str(d), "--games", str(a.chunk), "--players", str(a.players),
                             "--threads", str(a.threads), "--seed", str(1_000_000 + r * 1000 + c), "--search", a.search + ",play=net"])
                parts.append(load_iteration(d, spec))
            t1 = time.time()
            status(f"round {r + 1}: train")
            data = Data(parts, spec, a.conf, a.device)  # this round's games: held-out statistics
            row = {"round": r + 1, "decisions": data.n, **data.stats(model), "score": float(data.b["score_rel"][:, 0].mean())}
            prev = [load_iteration(d, spec) for d in sorted((run / "data").glob("r*"))
                   if (d / "done").exists() and r - a.window < int(d.name[1:4]) < r]
            if prev:
                del data
                data = Data(parts + prev, spec, a.conf, a.device)
            row["train_rows"] = data.n
            new = build(spec, {"arch": st["arch"], "model": model.state_dict()}, a.device)
            torch.manual_seed(r)
            row |= train_round(new, anchor or model, data, a.epochs, a.lr, a.minibatch, a.vcoef, np.random.default_rng(r))
            if not all(torch.isfinite(p).all() for p in new.parameters()):
                raise RuntimeError("non-finite weights; not saved")
            model, r = new, r + 1
            export(model, run / "nets" / f"r{r:03d}.safetensors", run.name, r)
            save(state_f, lambda t: torch.save({"model": {k: v.cpu() for k, v in model.state_dict().items()}, "game": spec["game"], "arch": st["arch"], "round": r}, t))
            row |= {"collect_s": round(t1 - t0), "train_s": round(time.time() - t1), "when": time.strftime("%F %T")}
            with open(run / "log.jsonl", "a") as f:
                f.write(json.dumps(row) + "\n")
            for old in (run / "data").glob("r*"):
                if int(old.name[1:4]) <= r - a.window:
                    shutil.rmtree(old)
            left = deadline - time.time()
            frac = min(1.0, 1 - left / (a.hours * 3600))
            say(f"[{'#' * int(30 * frac):-<30}] {frac:.0%}  round {r}  departs {row['departs']:.1%}  value_ev {row['value_ev']:.3f}  "
                f"ent {row['ent']:.3f}  kl {row['kl']:.4f}  score {row['score']:.1f}  {time.time() - t0:.0f} s")
            evaluate(r)
        say("finished")
        status("finished")
    except (Stop, KeyboardInterrupt):
        say(f"stopped in round {r + 1}; rerun to continue")
        status("paused")
        sys.exit(0)


if __name__ == "__main__":
    main()
