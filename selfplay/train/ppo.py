#!/usr/bin/env python3
"""PPO self-play for any game layer that implements selfplay's Game trait.

    ppo.py --bin PATH/TO/<game>-sp --run DIR [--players 2] [--games 1000] [--iters 300]
           [--width 256] [--blocks 6] [--head 128] [--residual]
           [--lr 3e-4] [--lr-final X --anneal-start I --anneal-iters N]
           [--epochs 3] [--minibatch 4096] [--clip 0.2] [--ent 0.01]
           [--vcoef 1.0] [--pvcoef 0.5] [--auxcoef 0.1] [--gae 0.95]
           [--past-prob 0.2] [--past-every 10] [--eval-every 25] [--eval-deals 100]
           [--eval-vs SPEC] [--threads 12] [--lanes 64] [--device mps] [--seed 1]

The game binary provides `spec`, `collect` and `arena` (selfplay/src/cli.rs);
this script never imports game code.

Each iteration:
  1. Export the current net (DIR/nets/iNNNNN.safetensors).
  2. Collect --games games, sampling the policy at temperature 1. With
     --past-prob, one seat of a game is a past net (saved every --past-every
     iterations), chosen at random from the pool; its moves are not trained on.
  3. Run a PPO update on those records:
     - Clipped policy loss with normalised GAE advantages and an entropy bonus.
     - Reward: final score margin / score_scale at each seat's last decision.
       Margin is own score minus the mean of the others. There is no win
       term (TRAINING_LESSONS.md).
     - V for the advantages: the critic (it sees hidden information),
       predicting each seat's final score.
     - Also trained: the public value head (same target, no hidden input; for
       search later) and the auxiliary heads (the game's aux targets).
  4. Every --eval-every iterations, in the background: the argmax policy vs
     --eval-vs, and vs the latest panel net, on paired deals (arena).

Exploiters and diversity (selfplay/LEAGUE.md):
  --opp SPEC [--opp-seats N] [--opp-prob 1]: N seats (default all but one)
     of that share of games are SPEC (e.g. a frozen target's net), never
     trained on. An exploiter run: --init TARGET.state.pt --opp net:TARGET
     --past-prob 0 --eval-vs net:TARGET (the eval is then the deviation gain).
     Only one seat records, so use about 4x --games for the same records.
  --shape TARGET.state.pt [--shape-coef 1]: potential-based reward shaping
     (Minimax Exploiter): each recorded decision also gets coef x (phi(next)
     - phi(now)), phi = the frozen net's critic estimate of the seat's
     margin (0 at the end). It doesn't change the best policy (gamma 1), but
     gives credit along long chains.
  --explore-prob F [--explore-len 12] [--explore-temp inf] [--explore-mid 0]:
     untrained windows (KataGo-style): in a share F of games the first r
     decisions (r ~ exponential, mean --explore-len) are played at that
     temperature (inf = uniform) and not recorded; with --explore-mid M, 1-3
     decisions at a random point below decision M instead.
  --starts FILE --start-prob P: a share P of games start from archived
     positions (brass/ai `starts` writes FILE; Go-Explore-style restarts).
  --league FILE [--league-prob 0.2]: instead of the past-net pool, one seat
     of that share of games is an opponent picked each iteration from the
     league file by quality (train/league.py: PFSP over the main net's
     measured win share against each).
  --freeze-gain VP / --freeze-after N [--freeze-to LEAGUE.json]
     [--reset-from STATE.pt]: exploiter lifecycle (train/league.py): freeze
     the net into the league once its eval vs --eval-vs gains VP (lower CI
     bound) or after N iterations, then reset its weights.
  --style-set FILE [--style-prob 0.3]: style slots (LEAGUE.md D3): the net
     gets a style input; in that share of games one seat plays slot k >= 1,
     rewarded margin + lambda_k x sum(w x aux target) (FILE: {"styles":
     [{"name", "aux": {AUX_NAME: w}, "lambda"}], "floor": -8}). The aux
     head's predictions are that part's baseline. While a slot's margin is
     below "floor" VP its lambda shrinks x0.8 per iteration (and recovers
     x1.05 up to its start), so styles stay competent. Slot 0 is the main
     net: the only one evaluated; others make league opponents
     (`net:PATH~k`).
  Specs for --opp, --eval-vs and league entries may be `latest:RUN_DIR`
  (that run's newest kept net, re-resolved every iteration).

Search-guided mode (--search OPTS, e.g. "sims=16,k=4,turns=10,all=1";
options in selfplay/src/search.rs): every recorded move is chosen by the
Gumbel root search, which also records its improved policy over the legal
actions. The update then trains the policy toward those targets
(cross-entropy) instead of PPO, and the value heads toward the final scores
as before; the public value head (--pvcoef) is what the search uses at its
leaves. Collection is ~200x slower than plain play, so each update trains on
the last --window iterations (a replay window; their shards are kept until
they leave it). --init STATE.pt starts from another run's weights.

Critic generalisation (reports/FDN play run 2026-12-16.md: with one
iteration of games and 3 epochs the critic memorises each game's result):
  --value-window N: the critic and the public value head train on records
     from this iteration and the previous N-1 (kept in memory, emptied on
     resume), sampled uniformly, epochs x records rows per update; the
     policy and aux heads still train on this iteration only.
  --value-holdout F: a share F of this iteration's games is kept out of the
     value losses; after the update, critic_ev_fit (on games trained on) and
     critic_ev_hold (on the held-out ones) are logged. A large gap is
     memorisation.
  --value-detach: the value heads read the trunk without training it
     (stop-gradient), so memorising games can't reshape the policy's
     features; only the heads' own layers fit the value targets.
  --critic-dense W: the critic is a separate small net (width W, one block)
     that reads the dense observation and hidden features only: no card ids
     (a bag of card ids tells games apart, so a critic that reads them
     memorises) and no shared trunk. Offline on fdn-play-night1's games it
     explained 0.35 of held-out outcome variance against <= 0.07 for the
     shared-trunk critic (reports/Critic study 2026-12-17.md). Pair with
     --value-detach so the public value head can't memorise into the trunk.
  --adv-keep F: only the fraction F of an iteration's decisions with the largest
     |advantage| enter the policy loss and the entropy bonus; the rest still
     train the value heads. Most decisions change nothing about a game, and
     their advantages are mostly noise.
  --adv-fallback T: while critic_ev (measured before the update, on this
     iteration's games) is <= T, advantages are the normalised outcome
     (GAE with no critic, lambda 1), so a critic worse than none can't add
     noise to the policy gradient. Logged as adv_fallback.

Inputs from other jobs (--fresh ENV=HOURS): every row of log.jsonl carries a
fingerprint of each file the run's environment names (decks, reward models),
and ppo.log says when one changes. With --fresh MTG_HUMAN_DECKS=12 the run
stops when that file has not been written for 12 hours.

Weight averaging (--avg N): the weights of one iteration carry the noise of
the last few updates; their running average over about the last N iterations
does not. It plays no part in training: it is exported to
DIR/nets-avg/iNNNNN.safetensors at every eval, and the evals play it. In the
MTG bridge run the average of 91 flat iterations beat the last net by 2.5
points of win rate (mtg/research/bridge2). To start a run from an average:
mtg/tools/avg_nets.py --state.

Start weights (--init, --reset-from, --shape) must be for this run's game, by
the name its spec gives ("mtg-play:set:FDN"): a new run stops otherwise. An MTG
net moves to another card list with mtg/tools/net_to_set.py. --init-game NAME
names the game of an old state file that doesn't say.

Runs live in DIR. The state (model, optimiser, iteration, RNG) is saved
atomically each iteration, so rerunning the same command resumes.
- Game logs: DIR/games/iNNNNN.bin.zst, about 2 bytes per decision. They are
  kept, and replay exactly.
- Training shards are deleted after each update.
- DIR/status.json and DIR/log.jsonl track progress (tools/watch.py draws the
  bar).

Ctrl-C (or SIGTERM, or a file DIR/STOP) once: stop after the current
iteration. Twice (or DIR/STOP containing "now"): exit now (the last saved
iteration is kept). selfplay/tools/trainctl.py moves runs between machines.

The program (--bin) is copied to DIR/bin when a run starts, and the run goes on
with that copy whatever is built later. --repin takes --bin instead. config.json
has what the program says it was built from ("program"); every change of it, by
--repin or by a move to another computer, goes into ppo.log and into "changes".
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
try:
    import resource  # POSIX only
except ImportError:
    resource = None
import shutil
import socket
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shared_collect
from program import check_program, take_program  # noqa: E402
from model import EXPORTED, Net, check_game, entity_table, export, replace_file  # noqa: E402
from shards import DevRagged, Ragged, concat_iterations, load_iteration  # noqa: E402
from league import League, Lifecycle, eval_name, resolve_spec  # noqa: E402

NEW_HEADS = ("critic_lead.", "dc_", "style.", "ent1.", "ent_out.", "ent_ctx.", "ent_act.")  # heads --init may lack
# Training-only critic parameters: they never reach the policy, so --warmup
# trains them (and only them) while the policy stays put.
CRITIC_ONLY = ("critic1.", "critic2.", "critic_lead.", "hid_stem.", "hsparse.", "dc_")
LOGP_FLOOR = float(np.log(1e-3))  # plan runs: no further push-down below 0.1%

STOP = {"n": 0}
CHILD = {"p": None}
PANEL = (10, 30, 100, 300, 1000, 3000, 10000)


def watch_stop_file(path: Path):
    """Cross-platform stop request (tools/trainctl.py writes DIR/STOP):
    "now" stops at once (kills the running collect; the last saved iteration
    is kept), anything else after the current iteration."""
    def loop():
        while True:
            time.sleep(2)
            try:
                how = path.read_text().strip()
            except OSError:
                continue
            STOP["n"] = max(STOP["n"], 1)
            if how == "now" and CHILD["p"] is not None:
                CHILD["p"].kill()
    threading.Thread(target=loop, daemon=True).start()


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
        with open(log, "a", encoding="utf-8") as f:
            f.write(line + "\n")


def atomic_write(path: Path, text: str):
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text)
    replace_file(tmp, path)


class PhaseTimer:
    """PPO_PROFILE=1: seconds of each phase of the update (load, old_logp,
    gae, train, save, stats), logged per iteration as row["phases"]. Each
    mark waits for the device first, so device work lands in the phase that
    queued it. Off (the default), marks cost nothing and never synchronize."""

    def __init__(self, dev: torch.device):
        self.on = bool(os.environ.get("PPO_PROFILE"))
        self.dev = dev
        self.out: dict[str, float] = {}
        self.t = 0.0

    def _sync(self):
        if self.dev.type == "cuda":
            torch.cuda.synchronize()
        elif self.dev.type == "mps":
            torch.mps.synchronize()

    def start(self):
        if self.on:
            self._sync()
            self.out, self.t = {}, time.time()

    def mark(self, name: str):
        if self.on:
            self._sync()
            now = time.time()
            self.out[name] = round(self.out.get(name, 0.0) + now - self.t, 3)
            self.t = now


def atomic_torch_save(obj, path: Path):
    tmp = path.with_name(path.name + ".tmp")
    torch.save(obj, tmp)
    with open(tmp, "r+b") as f:  # writable: fsync needs it on Windows
        os.fsync(f.fileno())
    replace_file(tmp, path)


def hms(s: float) -> str:
    s = max(0, int(s))
    return f"{s // 3600}:{s // 60 % 60:02d}:{s % 60:02d}"


def bar(done: int, total: int, width: int = 30) -> str:
    f = done / max(1, total)
    k = round(f * width)
    return "[" + "#" * k + "-" * (width - k) + f"] {done}/{total} {100 * f:5.1f}%"


def lead_rel(score_rel: np.ndarray, n: np.ndarray) -> np.ndarray:
    """Per relative seat: its score minus the best other present seat's."""
    P = score_rel.shape[1]
    present = np.arange(P)[None, :] < n[:, None]
    s = np.where(present, score_rel, -np.inf)
    out = np.zeros_like(score_rel)
    for r in range(P):
        others = np.delete(s, r, axis=1).max(1)
        out[:, r] = np.where(present[:, r], score_rel[:, r] - others, 0.0)
    return out


def margin_rel(score_rel: np.ndarray, n: np.ndarray) -> np.ndarray:
    """Seat 0's score minus the mean of the other present seats."""
    P = score_rel.shape[1]
    present = np.arange(P)[None, :] < n[:, None]
    others = (score_rel * present).sum(1) - score_rel[:, 0]
    return score_rel[:, 0] - others / np.maximum(n - 1, 1)


def gae(game: np.ndarray, mover: np.ndarray, real: np.ndarray, v: np.ndarray, lam: float,
        phi: np.ndarray | None = None, coef: float = 0.0):
    """GAE (gamma 1) over each (game, seat) decision sequence in record order;
    reward `real` at the seat's last decision. With `phi`, each decision also
    gets coef x (phi(next decision) - phi(this one)), phi = 0 after the last
    (potential-based shaping)."""
    order = np.lexsort((np.arange(len(game)), mover, game))
    adv = np.zeros(len(game), dtype=np.float32)
    g, m = game[order], mover[order]
    brk = np.flatnonzero((g[1:] != g[:-1]) | (m[1:] != m[:-1])) + 1
    for seq in np.split(order, brk):
        last = 0.0
        for j in range(len(seq) - 1, -1, -1):
            i = seq[j]
            nxt = real[i] if j == len(seq) - 1 else v[seq[j + 1]]
            r = 0.0
            if phi is not None:
                r = coef * ((0.0 if j == len(seq) - 1 else phi[seq[j + 1]]) - phi[i])
            last = (r + nxt - v[i]) + lam * last
            adv[i] = last
    return adv, adv + v


def value_pool(b: dict, n: int, scale: float, present_np: np.ndarray, lead_t: bool, styles: bool,
               sp_r, hsp_r, vbuf: list, holdout: float, rows: int, rng, dev) -> dict:
    """The value heads' training rows for one update (--value-window /
    --value-holdout): `rows` records drawn uniformly from this iteration's
    games outside the holdout and every record of the past iterations in
    `vbuf`, gathered once and put on the device.
    -> {"obs", "hid", "base", "t", "lead", "present", "style", "sp", "hsp"
    (device), "fit"/"hold" (this iteration's record indices), "entry" (this
    iteration, for vbuf), "pool_rows"}."""
    small = lambda r: None if r is None else Ragged(r.flat.astype(np.int32), r.count)  # noqa: E731
    entry = {"obs": b["obs"], "hid": b["hid"], "base": b["base"], "n": n,
             "t": (b["score_rel"] / scale).astype(np.float32), "present": present_np,
             "lead": (lead_rel(b["score_rel"], b["n"]) / scale).astype(np.float32) if lead_t else None,
             "style": b["style"] if styles and "style" in b else None,
             "sp": small(sp_r), "hsp": small(hsp_r)}
    hold_g = rng.random(b["n_games"]) < holdout
    hold = hold_g[b["game"]]
    fit = np.flatnonzero(~hold)
    sources = [(entry, fit)] + [(e, np.arange(e["n"])) for e in vbuf]
    sizes = np.array([len(r) for _, r in sources], dtype=np.float64)
    k = rng.multinomial(rows, sizes / sizes.sum())
    parts = [(e, r[rng.integers(0, len(r), kk)]) for (e, r), kk in zip(sources, k) if kk]
    perm = rng.permutation(rows)

    def cat(key, dtype=None):
        if parts[0][0][key] is None:
            return None
        x = np.concatenate([e[key][r] for e, r in parts])[perm]
        return torch.from_numpy(x if dtype is None else x.astype(dtype)).to(dev)

    def cat_sparse(key):
        if parts[0][0][key] is None:
            return None
        vals, counts = [], []
        for e, r in parts:
            vals.append(e[key].take(r)[0].astype(np.int64))
            counts.append(e[key].count[r])
        allr = Ragged(np.concatenate(vals), np.concatenate(counts))
        # Shuffle like the dense columns.
        v_, _, _, _ = allr.take(perm)
        return DevRagged(Ragged(v_, allr.count[perm]), dev)

    return {"obs": cat("obs"), "hid": cat("hid"), "base": cat("base"), "t": cat("t"), "lead": cat("lead"),
            "present": cat("present"), "style": cat("style"), "sp": cat_sparse("sp"), "hsp": cat_sparse("hsp"),
            "rows": rows, "fit": fit, "hold": np.flatnonzero(hold), "entry": entry,
            "pool_rows": int(sizes.sum())}


def value_losses(model, vp: dict, step: int, mb: int, P: int, lead_t: bool):
    """Critic and public value losses on minibatch `step` of a value_pool."""
    rows = (np.arange(mb) + step * mb) % vp["rows"]
    sl = torch.from_numpy(rows).to(vp["t"].device)

    def sparse(r):
        return None if r is None else r.take(rows, sl)[:2]
    st = vp["style"][sl] if vp["style"] is not None else None
    _, v, c, _ = model(vp["obs"][sl], vp["hid"][sl], vp["base"][sl], sparse(vp["sp"]), sparse(vp["hsp"]), st)
    pm = vp["present"][sl].float()
    t = vp["t"][sl]
    vl = (((c[:, :P] - t) ** 2) * pm).sum() / pm.sum()
    if lead_t:
        vl = vl + (((c[:, P:] - vp["lead"][sl]) ** 2) * pm).sum() / pm.sum()
    pvl = (((v - t) ** 2) * pm).sum() / pm.sum()
    return vl, pvl


def init_weights(path: str) -> tuple[dict, dict]:
    """--init: (state dict, arch) from a state.pt or a play-time .safetensors
    net (which holds only the exported tensors)."""
    if path.endswith(".safetensors"):
        from safetensors import safe_open
        with safe_open(path, "pt") as f:
            meta = f.metadata()
            sd = {k: f.get_tensor(k) for k in f.keys()}
        if any(not k.startswith(EXPORTED) for k in sd):
            raise SystemExit(f"{path}: unexpected tensors")
        return sd, {"width": int(meta["width"]), "blocks": int(meta["blocks"]), "residual": meta["residual"] == "1",
                    "head": int(sd["value1.weight"].shape[0]),
                    "ids": "ent1.weight" not in sd or "sparse.weight" in sd,
                    "ent_hidden": int(sd["ent1.weight"].shape[0]) if "ent1.weight" in sd else 256,
                    "mode": int(meta.get("mode", 0)),
                    "styles": int(sd["style.weight"].shape[0]) if "style.weight" in sd else 0}
    st = torch.load(path, weights_only=False, map_location="cpu")
    return st["model"], st["arch"]


RAMDISK = Path("/Volumes/SelfplayScratch")
RAMDISK_GB = float(os.environ.get("SELFPLAY_RAMDISK_GB", "2"))


def scratch_root() -> Path | None:
    """Where an iteration's records go (hundreds of MB, read once, deleted
    seconds later), so they don't wear the SSD: $SELFPLAY_SCRATCH if set
    ("disk": the run directory); on macOS a RAM disk, made on first use. On
    Windows the game binary marks them temporary instead (records.rs), so
    they stay in the run directory there."""
    env = os.environ.get("SELFPLAY_SCRATCH")
    if env:
        return None if env == "disk" else Path(env)
    if sys.platform != "darwin":
        return None
    if RAMDISK.is_dir():
        return RAMDISK
    import fcntl
    lock = Path.home() / ".selfplay-ramdisk.lock"
    with open(lock, "w") as lf:
        fcntl.flock(lf, fcntl.LOCK_EX)
        if not RAMDISK.is_dir():
            try:
                dev = subprocess.run(["hdiutil", "attach", "-nomount", f"ram://{int(RAMDISK_GB * 2**30 / 512)}"],
                                     capture_output=True, text=True, check=True).stdout.strip()
                subprocess.run(["diskutil", "erasevolume", "HFS+", RAMDISK.name, dev],
                               capture_output=True, text=True, check=True)
            except (OSError, subprocess.CalledProcessError) as e:
                print(f"no RAM disk ({e}); iteration records go to the SSD", file=sys.stderr)
                return None
    return RAMDISK if RAMDISK.is_dir() else None


def dir_bytes(d: Path) -> int:
    return sum(f.stat().st_size for f in d.rglob("*") if f.is_file())


def rollback(run: Path, it: int):
    """state.pt is saved every few iterations, so a resume can go back past
    iterations whose outputs exist: drop those (they belong to a timeline the
    weights no longer match). Net iNNNNN is made at the start of iteration N
    from the weights saved with iter N, so it stays."""
    gone = 0
    for sub, keep in (("nets", lambda j: j <= it), ("nets-avg", lambda j: j <= it), ("games", lambda j: j < it), ("notes", lambda j: j < it),
                      ("eval", lambda j: j <= it)):
        for f in (run / sub).glob("i*"):
            try:
                j = int(f.name[1:6])
            except ValueError:
                continue
            if not keep(j):
                f.unlink(); gone += 1
    lf = run / "log.jsonl"
    if lf.exists():
        rows = lf.read_text().splitlines()
        kept = [r for r in rows if not r.strip() or json.loads(r).get("iter", 0) <= it]
        if len(kept) != len(rows):
            atomic_write(lf, "".join(r + "\n" for r in kept)); gone += len(rows) - len(kept)
    return gone


def keep_logs(d: Path, dst: Path):
    """Concatenate an iteration's game logs (zstd frames) into dst, atomically.
    The game's diagnostic notes (DIR/notes.jsonl, e.g. refused actions), if
    any, go to RUN/notes/iNNNNN.jsonl beside RUN/games/."""
    notes = d / "notes.jsonl"
    if notes.exists():
        nd = dst.parent.parent / "notes" / (dst.name.split(".")[0] + ".jsonl")
        if not nd.exists():
            nd.parent.mkdir(parents=True, exist_ok=True)
            tmp = nd.with_name(nd.name + ".tmp")
            shutil.copyfile(notes, tmp)
            os.replace(tmp, nd)
    if dst.exists():
        return
    tmp = dst.with_name(dst.name + ".tmp")
    with open(tmp, "wb") as f:
        for lf in sorted(d.glob("games-*.bin.zst")):
            f.write(lf.read_bytes())
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, dst)


class Inputs:
    """The files a run's environment names (decks, reward models: `env.json`), by fingerprint. Each iteration's row
    in log.jsonl carries them, so a feed that stopped is visible: one run trained 1,966 iterations on the first
    day's decks because the job that should have refreshed them never did."""

    def __init__(self, run: Path):
        try:
            keys = json.loads((run / "env.json").read_text())
        except (OSError, ValueError):
            keys = []
        self.files = {k: Path(os.environ[k]) for k in keys if os.environ.get(k) and Path(os.environ[k]).is_file()}
        self.seen: dict = {}

    def read(self) -> dict:
        for k, f in self.files.items():
            try:
                st = f.stat()
                if self.seen.get(k, (None,))[0] != (st.st_size, st.st_mtime_ns):
                    self.seen[k] = ((st.st_size, st.st_mtime_ns), hashlib.sha1(f.read_bytes()).hexdigest()[:8])
            except OSError:
                pass  # being replaced: the next iteration reads it
        return {k: v[1] for k, v in self.seen.items()}

    def stale(self, limits: list[str]) -> str | None:
        """The first `ENV=HOURS` of --fresh whose file has not been written for longer than that."""
        for lim in limits:
            k, h = lim.split("=")
            f = self.files.get(k)
            age = (time.time() - f.stat().st_mtime) / 3600 if f and f.exists() else math.inf
            if age > float(h):
                return f"{k} should be refreshed every {h} hours, but " + (f"was last written {age:.1f} hours ago" if f else "names no file")
        return None


EVAL_THREADS = 2  # per evaluation arena
ARENAS: list = []  # this process's evaluation arenas that may still be running


def game_threads(total: int) -> int:
    """Threads for collect: running evaluations come out of the run's own share, so it never uses more than TOTAL."""
    ARENAS[:] = [p for p in ARENAS if p.poll() is None]
    return max(1, total - EVAL_THREADS * len(ARENAS))


def run_arena(bin_: Path, a: str, b: str, deals: int, players: int, out: Path, threads: int, seed: int):
    """Detached arena; writes OUT (JSON) when done."""
    out.parent.mkdir(exist_ok=True)
    cmd = [str(bin_), "arena", "--a", a, "--b", b, "--deals", str(deals), "--players", str(players),
           "--threads", str(threads), "--seed", str(seed), "--quiet"]
    # A small python wrapper (works on Windows too) renames the result into place.
    py = ("import os, subprocess, sys\n"
          "out = sys.argv[1]\n"
          "with open(out + '.tmp', 'wb') as o, open(out + '.err', 'wb') as e:\n"
          "    rc = subprocess.run(sys.argv[2:], stdout=o, stderr=e).returncode\n"
          "if rc == 0:\n"
          "    os.replace(out + '.tmp', out)\n"
          "    os.remove(out + '.err')\n")
    kw = {"creationflags": 0x00000200 | 0x00000008} if os.name == "nt" else {"start_new_session": True}
    ARENAS.append(subprocess.Popen([sys.executable, "-c", py, str(out), *cmd], stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL, **kw))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True, help="the game layer's binary (spec/collect/arena)")
    ap.add_argument("--run", required=True, help="run directory (put it under a *.nosync dir)")
    ap.add_argument("--repin", action="store_true", help="go on with --bin instead of the copy in DIR/bin (see above)")
    ap.add_argument("--players", type=int, default=2)
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--iters", type=int, default=None, help="default 300 for a new run; on resume, keeps the run's value unless given")
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=6)
    ap.add_argument("--head", type=int, default=128)
    ap.add_argument("--ids", action=argparse.BooleanOptionalAction, default=True,
                    help="games with an entity table: --no-ids reads entities only through the table (transfers to unseen ones)")
    ap.add_argument("--ent-hidden", dest="ent_hidden", type=int, default=256)
    ap.add_argument("--residual", action="store_true", help="value/critic predict the remainder over the game's baseline")
    ap.add_argument("--warmup", type=int, default=0,
                    help="first N iterations train only the value heads (e.g. after adding a head to --init weights)")
    ap.add_argument("--target", choices=("mean", "lead"), default="mean",
                    help="reward: own score minus the mean of the others (mean) or minus the best other (lead)")
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--lr-final", type=float, default=None)
    ap.add_argument("--anneal-start", type=int, default=None)
    ap.add_argument("--anneal-iters", type=int, default=None)
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--minibatch", type=int, default=4096)
    ap.add_argument("--clip", type=float, default=0.2)
    ap.add_argument("--ent", type=float, default=0.01)
    ap.add_argument("--vcoef", type=float, default=1.0, help="critic (hidden-info) loss weight")
    ap.add_argument("--pvcoef", type=float, default=0.5, help="public value head loss weight")
    ap.add_argument("--auxcoef", type=float, default=0.1)
    ap.add_argument("--gae", type=float, default=0.95)
    ap.add_argument("--past-prob", type=float, default=0.2)
    ap.add_argument("--past-every", type=int, default=10)
    ap.add_argument("--eval-every", type=int, default=25)
    ap.add_argument("--eval-deals", type=int, default=100)
    ap.add_argument("--eval-vs", default=None, help="arena spec; default: the game's spec eval_opponent")
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--lanes", type=int, default=128)  # games in flight per thread (2026-12-16 A/B: 128 beat 64)
    ap.add_argument("--device", default="mps")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--search", default=None, help="search-guided mode: search options for collect (see above)")
    ap.add_argument("--window", type=int, default=5, help="search mode: train on the last N iterations")
    ap.add_argument("--search-coef", type=float, default=0.0,
                    help="search mode: > 0 keeps the PPO loss on every decision and adds this weight x the "
                         "cross-entropy to the search targets (needs search option play=net and --window 1; "
                         "0 = pure distillation, which collapsed 4p-search80)")
    ap.add_argument("--search-conf", type=float, default=0.0,
                    help="with --search-coef: only searched rows whose improved policy puts at least this "
                         "much on one move count")
    ap.add_argument("--search-target", default="improved", choices=["improved", "argmax"],
                    help="search mode: cross-entropy to the improved policy, or one-hot at its argmax "
                         "(the improved policy flattened 2p pilot-b: entropy 0.5 -> 1.5; the move search "
                         "played is no fix, it is a Gumbel sample of that same policy)")
    ap.add_argument("--init", default=None, help="start from these weights (another run's state.pt)")
    ap.add_argument("--init-game", default=None, metavar="NAME", help="the game --init (--reset-from, --shape) was trained on, if the file doesn't say")
    ap.add_argument("--mode", type=int, default=None,
                    help="how the game asks the trained net for its decisions (Game::set_mode); default: as the --init net, else 0")
    ap.add_argument("--plan", type=int, default=0, help="forced exploration plan id (the game's plan_moves); 0 = none")
    ap.add_argument("--plan-prob", type=float, default=0.0, help="share of games with one seat on --plan")
    ap.add_argument("--opp", default=None, help="opponent SPEC for --opp-seats seats (never trained on)")
    ap.add_argument("--opp-seats", type=int, default=None, help="default: all but one")
    ap.add_argument("--opp-prob", type=float, default=1.0)
    ap.add_argument("--shape", default=None, help="frozen STATE.pt whose critic shapes the reward (exploiters)")
    ap.add_argument("--shape-coef", type=float, default=1.0)
    ap.add_argument("--explore-prob", type=float, default=0.0)
    ap.add_argument("--explore-len", type=float, default=12.0)
    ap.add_argument("--explore-temp", default="inf")
    ap.add_argument("--explore-mid", type=int, default=0)
    ap.add_argument("--starts", default=None, help="start-position archive (JSONL)")
    ap.add_argument("--start-prob", type=float, default=0.0)
    ap.add_argument("--league", default=None, help="league file: quality-sampled opponents (train/league.py)")
    ap.add_argument("--league-prob", type=float, default=0.2)
    ap.add_argument("--freeze-gain", type=float, default=None, help="exploiter: freeze at this eval gain (VP)")
    ap.add_argument("--freeze-after", type=int, default=None, help="exploiter: freeze after this many iterations")
    ap.add_argument("--freeze-to", default=None, help="league file that frozen exploiters join")
    ap.add_argument("--reset-from", default=None, help="STATE.pt to reset to after a freeze (default --init)")
    ap.add_argument("--style-set", default=None, help="style slots file (see above)")
    ap.add_argument("--style-prob", type=float, default=0.3)
    ap.add_argument("--value-window", dest="value_window", type=int, default=1,
                    help="value heads train on the last N iterations' records (see above)")
    ap.add_argument("--value-holdout", dest="value_holdout", type=float, default=0.0,
                    help="share of games kept out of the value losses; logs critic_ev_fit / critic_ev_hold")
    ap.add_argument("--value-detach", dest="value_detach", action="store_true",
                    help="value heads don't train the shared trunk (see above)")
    ap.add_argument("--critic-dense", dest="critic_dense", type=int, default=0,
                    help="the critic is its own small net of this width on dense features only (see above)")
    ap.add_argument("--adv-fallback", dest="adv_fallback", type=float, default=None,
                    help="while critic_ev <= this, advantages ignore the critic (see above)")
    ap.add_argument("--adv-keep", dest="adv_keep", type=float, default=1.0,
                    help="share of decisions, those with the largest |advantage|, that steer the policy (see above)")
    ap.add_argument("--qadv", type=float, default=None,
                    help="advantages from an action-value critic (qadv.py): Q - V of the action taken plus this share of what "
                         "came after it (0 = the action critic alone, 1 = the result minus V). Off when not given")
    ap.add_argument("--qadv-window", dest="qadv_window", type=int, default=10, help="updates of games the action critic trains on")
    ap.add_argument("--avg", type=int, default=0,
                    help="keep a running average of the weights over about the last N iterations and evaluate that (0 = off)")
    ap.add_argument("--fresh", action="append", default=None, metavar="ENV=HOURS",
                    help="stop when the file this environment variable names (say MTG_HUMAN_DECKS) is older than HOURS: whatever should refresh it has broken")
    ap.add_argument("--stop-at", type=float, default=None,
                    help="unix time: stop after the iteration that passes it (also respected on resume)")
    a = ap.parse_args()
    began = time.time()
    for f in (sys.stdout, sys.stderr):
        f.reconfigure(errors="replace")  # Windows' own encoding lacks letters that card names have
    if a.past_every <= 0 or a.eval_every <= 0:
        ap.error("--past-every and --eval-every must be positive")
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)

    run = Path(a.run).resolve()
    prog, pinned, spec = check_program(run, Path(a.bin), a.repin)  # before anything in the folder is touched
    (run / "nets").mkdir(parents=True, exist_ok=True)
    (run / "games").mkdir(exist_ok=True)
    (run / "iters").mkdir(exist_ok=True)
    log = run / "ppo.log"
    (run / "ppo.pid").write_text(str(os.getpid()))
    if (run / "STOP").exists() and (run / "STOP").stat().st_mtime < began:
        (run / "STOP").unlink(missing_ok=True)  # an order to an earlier trainer, not to this one
    watch_stop_file(run / "STOP")

    # launchd's default limit (256 open files) is too low for collect with many threads.
    if resource is not None:
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        want = 8192 if hard == resource.RLIM_INFINITY else min(8192, hard)
        if soft < want:
            resource.setrlimit(resource.RLIMIT_NOFILE, (want, hard))
    cfg_path = run / "config.json"
    program = take_program(run, prog, pinned, spec, lambda m: say(m, log))
    ent_rows = entity_table(pinned, run / "entities.f32", spec)
    if not (run / "spec.json").exists():
        atomic_write(run / "spec.json", json.dumps(spec))

    if cfg_path.exists():
        cfg = json.loads(cfg_path.read_text())
        ch = {k: v for k, v in (("lr_final", a.lr_final), ("anneal_start", a.anneal_start),
                                 ("anneal_iters", a.anneal_iters), ("iters", a.iters), ("stop_at", a.stop_at))
              if v is not None and cfg.get(k) != v}
        if ch:
            cfg.update(ch)
            cfg.setdefault("changes", []).append({"when": time.strftime("%F %T"), **ch})
            atomic_write(cfg_path, json.dumps(cfg, indent=1) + "\n")
        for k, v in vars(a).items():
            if k in cfg and k not in ("lr_final", "anneal_start", "anneal_iters", "iters", "stop_at", "run", "bin") \
                    and v != cfg[k] and v != ap.get_default(k):
                say(f"note: --{k.replace('_', '-')} {v} ignored on resume (the run uses {cfg[k]})", log)
    else:
        if a.search and (a.value_window > 1 or a.value_holdout > 0):
            sys.exit("--value-window / --value-holdout are for PPO runs (search mode has its own --window)")
        if a.search_coef > 0 and (not a.search or "play=net" not in a.search or a.window != 1):
            sys.exit("--search-coef needs --search with play=net and --window 1 (PPO must train on this iteration's on-policy games only)")
        for w_ in (a.init, a.reset_from, a.shape):
            if w_:
                check_game(w_, spec["game"], a.init_game)
        cfg = {"kind": "search" if a.search else "ppo", **{k: v for k, v in vars(a).items() if k != "repin"}, "bin": str(pinned), "program": program, "first_start": time.time()}
        if a.init:
            # The architecture comes from the weights we start from.
            cfg.update(init_weights(a.init)[1])
        cfg["mode"] = a.mode if a.mode is not None else cfg.get("mode") or 0
        cfg["iters"] = cfg["iters"] if cfg["iters"] is not None else 300
        atomic_write(cfg_path, json.dumps(cfg, indent=1) + "\n")
    if not cfg.get("eval_vs"):
        cfg["eval_vs"] = spec.get("eval_opponent", "random")
    dev = torch.device(a.device)
    scale = spec["score_scale"]
    shaper = None
    if cfg.get("shape"):
        sst = torch.load(cfg["shape"], weights_only=False, map_location="cpu")
        shaper = Net(spec, **sst["arch"])
        shaper.load_state_dict(sst["model"])
        if ent_rows is not None:
            shaper.set_entities(ent_rows)
        shaper.to(dev).eval()
        for p_ in shaper.parameters():
            p_.requires_grad_(False)

    st_path = run / "state.pt"
    if st_path.exists():
        st = torch.load(st_path, weights_only=False, map_location="cpu")
        model = Net(spec, **st["arch"])
        model.load_state_dict(st["model"])
        if ent_rows is not None:
            model.set_entities(ent_rows)
        model.to(dev)
        opt = torch.optim.Adam(model.parameters(), lr=cfg["lr"])
        opt.load_state_dict(st["opt"])
        it = st["iter"]
        rng = np.random.default_rng()
        rng.bit_generator.state = st["rng"]
        torch.set_rng_state(st["torch_rng"])
        life_state = st.get("life")
        style_lam = st.get("style_lambda")
        avg = st.get("avg")
        dropped = rollback(run, it)
        say(f"resumed at iteration {it}" + (f" (dropped {dropped} outputs of later, unsaved iterations)" if dropped else ""), log)
    else:
        torch.manual_seed(cfg["seed"])
        n_sty = 1 + len(json.loads(Path(cfg["style_set"]).read_text())["styles"]) if cfg.get("style_set") \
            else int(cfg.get("styles", 0))
        model = Net(spec, width=cfg["width"], blocks=cfg["blocks"], head=cfg["head"], residual=cfg["residual"],
                    lead=cfg.get("target") == "lead", styles=n_sty, ids=cfg.get("ids", True),
                    ent_hidden=cfg.get("ent_hidden", 256), critic_dense=cfg.get("critic_dense", 0), mode=cfg["mode"]).to(dev)
        if ent_rows is not None:
            model.set_entities(ent_rows)
        if cfg.get("init"):
            sd, _ = init_weights(cfg["init"])
            missing, unexpected = model.load_state_dict(sd, strict=False)
            # A play-time net file has no critic or aux heads: those start fresh.
            fresh_ok = NEW_HEADS if cfg["init"].endswith(".pt") else ("",)
            if unexpected or any(not k.startswith(fresh_ok) for k in missing):
                raise SystemExit(f"--init weights don't fit: missing {missing}, unexpected {unexpected}")
            if missing:
                say(f"start fresh: {sorted(missing)}" + ("" if cfg.get("warmup") or not any(k.startswith("critic") for k in missing) else
                    "  (consider --warmup so the new critic settles before the policy moves)"), log)
            say(f"initialised from {cfg['init']}", log)
        opt = torch.optim.Adam(model.parameters(), lr=cfg["lr"])
        it = 0
        life_state = None
        style_lam = None
        avg = None
        rng = np.random.default_rng(cfg["seed"])
        say(f"new run {run.name}: {json.dumps({k: v for k, v in cfg.items() if k != 'changes'})}", log)

    if cfg.get("avg"):
        avg = {"n": avg["n"], "w": {k: v.to(dev) for k, v in avg["w"].items()}} if avg else \
            {"n": 0, "w": {k: v.detach().clone() for k, v in model.state_dict().items()}}

    def export_avg(out: Path):
        m = Net(spec, **model.arch())
        m.load_state_dict({k: v.detach().cpu() for k, v in avg["w"].items()})
        if ent_rows is not None:
            m.set_entities(ent_rows)
        export(m, out, f"ppo {run.name}: average of about {min(avg['n'], cfg['avg'])} iterations up to {it}", it)

    league = League(cfg["league"], run) if cfg.get("league") else None
    sty = json.loads(Path(cfg["style_set"]).read_text()) if cfg.get("style_set") else None
    if sty:
        aux_ix = {nm: i for i, nm in enumerate(spec["aux_names"])}
        # W[k] = aux weights of slot k (slot 0, the main net: none).
        W = np.zeros((1 + len(sty["styles"]), len(aux_ix)), dtype=np.float32)
        lam0 = np.zeros(len(W), dtype=np.float32)
        for k, s_ in enumerate(sty["styles"], 1):
            for nm, w_ in s_["aux"].items():
                if nm not in aux_ix:
                    raise SystemExit(f"--style-set: no aux target {nm!r} (the game has {list(aux_ix)})")
                W[k, aux_ix[nm]] = w_
            lam0[k] = s_.get("lambda", 1.0)
        style_lam = np.array(style_lam if style_lam is not None else lam0, dtype=np.float32)
    life = Lifecycle(cfg, run, life_state) if (cfg.get("freeze_gain") is not None or cfg.get("freeze_after")) else None

    def lr_at(i):
        if cfg.get("lr_final") is None or not cfg.get("anneal_iters"):
            return cfg["lr"]
        f = min(1.0, max(0.0, (i - (cfg.get("anneal_start") or 0)) / cfg["anneal_iters"]))
        return cfg["lr"] + f * (cfg["lr_final"] - cfg["lr"])

    # Finish what a crash between "state saved" and "cleanup done" left behind.
    searching_run = bool(cfg.get("search"))
    scratch = None if searching_run else scratch_root()
    scratch_iters = scratch / run.resolve().as_posix().strip("/").replace("/", "_") if scratch else None
    save_every = int(cfg.get("save_every", 10))
    last_bytes = 0
    saved = {"it": it, "fn": None}
    for old_d in [*(run / "iters").glob("i*"), *(scratch_iters.glob("i*") if scratch_iters else [])]:
        j = int(old_d.name[1:])
        keep = cfg.get("search") and j >= it - cfg["window"] and (old_d / "done").exists()
        if j < it and not keep:
            if (old_d / "done").exists():
                keep_logs(old_d, run / "games" / f"i{j:05d}.bin.zst")
            shutil.rmtree(old_d)
    t_start, it_start = time.time(), it
    # Past iterations' records for the value heads (--value-window), newest last.
    vbuf: list[dict] = []
    total = cfg["iters"]
    stop_at = cfg.get("stop_at")
    prof = PhaseTimer(dev)
    inputs = Inputs(run)
    fed: dict = {}
    qadv_state = [None]  # --qadv: the action critic, made at the first update that uses it
    while it < total and STOP["n"] == 0:
        if stop_at and time.time() >= stop_at:
            say("reached --stop-at", log)
            break
        if why := inputs.stale(cfg.get("fresh") or []):
            say(f"STOPPED: {why}. Mend the feed (or edit \"fresh\" in config.json), then start again.", log)
            break
        now = inputs.read()
        if now != fed:
            say("reads " + ", ".join(f"{k} {fed[k] + ' -> ' if k in fed else ''}{v}" for k, v in now.items() if fed.get(k) != v), log)
            fed = now
        t0 = time.time()
        for g in opt.param_groups:
            g["lr"] = lr_at(it)
        net = run / "nets" / f"i{it:05d}.safetensors"
        if not net.exists():
            export(model, net, f"ppo {run.name} iteration {it}", it)
        pool = sorted(p for p in (run / "nets").glob("i*.safetensors")
                      if int(p.stem[1:]) % cfg["past_every"] == 0 and int(p.stem[1:]) < it)
        d = run / "iters" / f"i{it:05d}"
        if scratch_iters and not d.exists():
            # Room for this iteration's records on the RAM disk? Else the SSD, this once.
            try:
                free = shutil.disk_usage(scratch).free
            except OSError:
                free = 0
            if free > max(1.5 * last_bytes, 600e6):
                d = scratch_iters / f"i{it:05d}"
        if d.exists() and not (d / "done").exists():
            shutil.rmtree(d)
        pick_f = d / "league_pick.json"
        if not d.exists():
            pick = league.pick(rng, pool) if league else None
            if pick:
                d.mkdir(parents=True)
                atomic_write(pick_f, json.dumps(pick))
            cmd = [str(pinned), "collect", "--net", str(net), "--out", str(d), "--games", str(cfg["games"]),
                   "--players", str(cfg["players"]), "--threads", str(game_threads(a.threads)), "--lanes", str(a.lanes),
                   "--seed", str(cfg["seed"] * 1_000_003 + it)]
            if cfg.get("search"):
                cmd += ["--search", cfg["search"]]
            if cfg.get("plan"):
                cmd += ["--plan", str(cfg["plan"]), "--plan-prob", str(cfg["plan_prob"])]
            if pick:
                cmd += ["--opp", pick[1], "--opp-seats", "1", "--opp-prob", str(cfg["league_prob"])]
            elif cfg.get("opp"):
                cmd += ["--opp", resolve_spec(cfg["opp"], run), "--opp-prob", str(cfg["opp_prob"])]
                if cfg.get("opp_seats") is not None:
                    cmd += ["--opp-seats", str(cfg["opp_seats"])]
            if cfg.get("explore_prob"):
                cmd += ["--explore-prob", str(cfg["explore_prob"]), "--explore-len", str(cfg["explore_len"]),
                        "--explore-temp", str(cfg["explore_temp"]), "--explore-mid", str(cfg["explore_mid"])]
            if sty:
                cmd += ["--styles", str(len(W)), "--style-prob", str(cfg["style_prob"])]
            if cfg.get("starts") and cfg.get("start_prob"):
                cmd += ["--starts", cfg["starts"], "--start-prob", str(cfg["start_prob"])]
            if pool and cfg["past_prob"] > 0 and not league:
                cmd += ["--past", str(pool[int(rng.integers(len(pool)))]), "--past-prob", str(cfg["past_prob"])]
            # Other computers may play part of this iteration (shared_collect.py).
            share = None
            helpers = [] if cfg.get("search") else shared_collect.helpers_for(run)
            if helpers:
                seed = cfg["seed"] * 1_000_003 + it
                share = shared_collect.start(run, cmd, it, seed, cfg["games"], spec, helpers, lambda m: say(m, log))
                if share:
                    cmd[cmd.index("--games") + 1] = str(share.local_games)
            t_local = time.time()
            CHILD["p"] = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            _, err = CHILD["p"].communicate()
            rc = CHILD["p"].returncode
            CHILD["p"] = None
            if rc != 0 or not (d / "done").exists():
                if STOP["n"]:
                    break
                raise RuntimeError(f"collect failed ({rc}): {err[-2000:]}")
            if share:
                merged = shared_collect.finish(share, d, time.time() - t_local, lambda m: say(m, log))
                if merged.get("missing") and not STOP["n"]:
                    shared_collect.top_up(d, cmd, merged["missing"], seed * 7 + 3, lambda m: say(m, log))
        coll = json.loads((d / "done").read_text())
        pick = json.loads(pick_f.read_text()) if pick_f.exists() else None
        t1 = time.time()
        prof.start()

        b = load_iteration(d, spec)
        if len(b["act"]) != coll["records"] or b["n_games"] != coll["games"]:
            raise RuntimeError(f"{d}: read {len(b['act'])} records / {b['n_games']} games, collect wrote {coll['records']} / {coll['games']}")
        searching = bool(cfg.get("search"))
        n_new = len(b["act"])
        if searching:
            # Replay window: this iteration plus the kept shards of the previous ones.
            win = [run / "iters" / f"i{j:05d}" for j in range(max(0, it - cfg["window"] + 1), it)]
            prev = [load_iteration(w, spec) for w in win if (w / "done").exists()]
            b = concat_iterations(prev + [b])
        n = len(b["act"])
        new_rows = np.arange(n - n_new, n)
        legal_r = Ragged(b["legal"].astype(np.int64), b["nlegal"])
        tgt_r = Ragged(b["target"], b["nlegal"]) if searching else None
        hastgt = torch.from_numpy(b["hastgt"]).to(dev) if searching else None
        afeat_r = Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
        sp_r = Ragged(b["sp"], b["nsp"]) if "sp" in b else None
        hsp_r = Ragged(b["hsp"], b["nhsp"]) if "hsp" in b else None
        obs = torch.from_numpy(b["obs"]).to(dev)
        hid = torch.from_numpy(b["hid"]).to(dev)
        base = torch.from_numpy(b["base"]).to(dev)
        act = torch.from_numpy(b["act"]).to(dev)
        P = spec["max_players"]
        present_np = np.arange(P)[None, :] < b["n"][:, None]
        present = torch.from_numpy(present_np).to(dev)
        t_score = torch.from_numpy(b["score_rel"] / scale).to(dev)
        t_aux = torch.from_numpy(b["aux_rel"] / scale).to(dev)
        lead_t = cfg.get("target") == "lead"
        P_ = spec["max_players"]
        if lead_t:
            t_lead = torch.from_numpy(lead_rel(b["score_rel"], b["n"]) / scale).to(dev)
            real = lead_rel(b["score_rel"], b["n"])[:, 0] / scale
        else:
            real = margin_rel(b["score_rel"], b["n"]) / scale

        # Ragged columns on the device, gathered there per minibatch (one copy
        # per iteration). SELFPLAY_HOST_GATHER=1: gather on the host and copy
        # every minibatch (the old way; same values).
        dev_gather = not os.environ.get("SELFPLAY_HOST_GATHER")
        if dev_gather:
            legal_d = DevRagged(legal_r, dev)
            afeat_d = DevRagged(afeat_r, dev) if afeat_r is not None else None
            sp_d = DevRagged(sp_r, dev) if sp_r is not None else None
            hsp_d = DevRagged(hsp_r, dev) if hsp_r is not None else None

        def fwd(rows: np.ndarray, sl=None):
            """Rows (numpy indices; sl: the same on the device, if at hand) ->
            log-probs over the padded legal actions, their mask, value,
            critic, aux."""
            if sl is None:
                sl = torch.from_numpy(rows).to(dev)
            if dev_gather:
                ids_f, row, col, L = legal_d.take(rows, sl)
                ids = torch.zeros((len(rows), L), dtype=torch.int64, device=dev)
                ids[row, col] = ids_f
                mask = torch.zeros((len(rows), L), dtype=torch.bool, device=dev)
                mask[row, col] = True

                def sparse(r):
                    return None if r is None else r.take(rows, sl)[:2]
                sp_, hsp_ = sparse(sp_d), sparse(hsp_d)
            else:
                ids_f, row, col, L = legal_r.take(rows)
                ids = np.zeros((len(rows), L), dtype=np.int64)
                ids[row, col] = ids_f
                mask = np.zeros((len(rows), L), dtype=bool)
                mask[row, col] = True
                ids, mask = torch.from_numpy(ids).to(dev), torch.from_numpy(mask).to(dev)

                def sparse(r):
                    if r is None:
                        return None
                    v, rr, _, _ = r.take(rows)
                    return torch.from_numpy(v).to(dev), torch.from_numpy(rr).to(dev)
                sp_, hsp_ = sparse(sp_r), sparse(hsp_r)

            st_ = torch.from_numpy(b["style"][rows]).to(dev) if model.styles and "style" in b else None
            z, v, c, ax = model(obs[sl], hid[sl], base[sl], sp_, hsp_, st_)
            a = None
            if afeat_r is not None:
                if dev_gather:
                    a = (afeat_d.take(rows, sl)[0], row, col)
                else:
                    f, _, _, _ = afeat_r.take(rows)
                    a = (torch.from_numpy(f).to(dev), torch.from_numpy(row).to(dev), torch.from_numpy(col).to(dev))
            lg = model.policy_logits(z, ids, mask, a)
            fwd.rows_cols = (row, col)
            return F.log_softmax(lg, dim=1), mask, v, c, ax

        def targets(rows: np.ndarray, L: int):
            """Search targets of these rows, padded like fwd's log-probs."""
            v, row, col, _ = tgt_r.take(rows)
            tg = np.zeros((len(rows), L), dtype=np.float32)
            tg[row, col] = v
            return torch.from_numpy(tg).to(dev)

        prof.mark("load")
        # Old log-probs and critic values (the collecting net = these weights).
        model.eval()
        old_lp = torch.zeros(n, device=dev)
        v_m = np.zeros(n, dtype=np.float32)
        phi = np.zeros(n, dtype=np.float32) if shaper is not None else None
        aux_pred = np.zeros((n, len(spec["aux_names"])), dtype=np.float32) if sty else None
        ent_k = np.zeros(n, dtype=np.float32)
        qadv_on = cfg.get("qadv") is not None and not searching and afeat_r is not None and dev_gather
        qadv_pi = []
        with torch.no_grad():
            for i in range(0, n, 8192):
                sl = slice(i, min(i + 8192, n))
                lp, lmask, _, c, ax_ = fwd(np.arange(sl.start, sl.stop))
                if sty:
                    aux_pred[sl] = ax_[:, 0, :].cpu().numpy()
                old_lp[sl] = lp.gather(1, act[sl][:, None])[:, 0]
                cn = c.cpu().numpy()
                v_m[sl] = cn[:, P_] if lead_t else margin_rel(cn, b["n"][sl])
                pe = lp.exp()
                ent_k[sl] = (-(pe * lp.masked_fill(~lmask, 0)).sum(1)).cpu().numpy()
                if qadv_on:
                    qadv_pi.append(pe[lmask])
                if shaper is not None:
                    rr = np.arange(sl.start, sl.stop)

                    def sparse_s(r):
                        if r is None:
                            return None
                        v_, ri, _, _ = r.take(rr)
                        return torch.from_numpy(v_).to(dev), torch.from_numpy(ri).to(dev)
                    _, _, cs, _ = shaper(obs[sl], hid[sl], base[sl], sparse_s(sp_r), sparse_s(hsp_r))
                    phi[sl] = margin_rel(cs[:, :P_].cpu().numpy(), b["n"][sl])
        # Rust inference vs PyTorch on the very same decisions.
        # (In search mode the recorded log-prob is the search's, not the net's.)
        aux_search = searching and cfg.get("search_coef", 0.0) > 0
        parity = 0.0 if searching and not aux_search else float(np.abs(old_lp.cpu().numpy() - b["logp"]).max())
        real_m = real
        if sty:
            # Styled seats: reward and baseline both get lambda_k x w_k . aux
            # (aux in network units, like `real`).
            k_ = b["style"]
            extra_real = style_lam[k_] * (b["aux_rel"][:, 0, :] / scale * W[k_]).sum(1)
            extra_v = style_lam[k_] * (aux_pred * W[k_]).sum(1)
            real = real + extra_real
            v_m = v_m + extra_v
        prof.mark("old_logp")
        ev = 1.0 - np.var(real - v_m) / max(np.var(real), 1e-9)
        fallback = cfg.get("adv_fallback") is not None and ev <= cfg["adv_fallback"]
        if fallback:
            # The critic is worse than no baseline: plain Monte Carlo returns.
            adv, ret = gae(b["game"], b["mover"], real, np.zeros_like(v_m), 1.0, phi, cfg.get("shape_coef", 0.0))
        else:
            adv, ret = gae(b["game"], b["mover"], real, v_m, cfg["gae"], phi, cfg.get("shape_coef", 0.0))
        qadv_stats = {}
        if qadv_on and not sty and shaper is None:
            # The action critic judges this update's games before it trains on them (qadv.py). `ret`, the critic's
            # target, stays as plain GAE made it.
            if qadv_state[0] is None:
                from qadv import QAdv
                qadv_state[0] = QAdv(spec, dev, window=cfg.get("qadv_window", 10))
            from qadv import q_gae, seat_next
            QB = qadv_state[0].batch(obs, hid, afeat_d.flat, legal_d.flat, legal_d.count, act, torch.cat(qadv_pi),
                                     seat_next(b["game"], b["mover"], real, v_m) - v_m)
            a_q = qadv_state[0].judge(QB)
            if a_q is not None and not fallback:
                adv = q_gae(b["game"], b["mover"], real, v_m, v_m + a_q, cfg["qadv"])
            qadv_state[0].learn(QB)
            qadv_stats = dict(qadv_state[0].stats, q_used=int(a_q is not None and not fallback))
        advn = (adv - adv.mean()) / (adv.std() + 1e-8)
        t_adv = torch.from_numpy(advn.astype(np.float32)).to(dev)

        keep = None
        if cfg.get("adv_keep", 1.0) < 1.0 and not searching:
            # The top share exactly (ties broken by order), on the device.
            top = np.argsort(-np.abs(advn), kind="stable")[:max(1, round(cfg["adv_keep"] * n))]
            keep = np.zeros(n, dtype=np.float32)
            keep[top] = 1.0
            t_keep = torch.from_numpy(keep).to(dev)
        prof.mark("gae")
        vsep = not searching and (cfg.get("value_window", 1) > 1 or cfg.get("value_holdout", 0.0) > 0)
        if vsep:
            vpool = value_pool(b, n, scale, present_np, lead_t, model.styles, sp_r, hsp_r, vbuf,
                               cfg.get("value_holdout", 0.0), cfg["epochs"] * n, rng, dev)
            vstep = 0
        prof.mark("value_pool")
        model.train()
        model.value_detach = bool(cfg.get("value_detach"))
        # Warm-up: only the critic's own layers train, so a new head's early
        # errors can't reach the shared trunk (and through it the policy).
        warm = it < cfg.get("warmup", 0)
        for pn, p_ in model.named_parameters():
            p_.requires_grad_(not warm or pn.startswith(CRITIC_ONLY))
        stats = {"pl": 0.0, "ent": 0.0, "vl": 0.0, "pvl": 0.0, "auxl": 0.0, "kl": 0.0, "clip": 0.0, "k": 0}
        # Summed on the device and read once after the epochs: an .item() per
        # minibatch would make the host wait for the device every step.
        dstats = torch.zeros(7, device=dev)
        skipped = 0
        # Benchmarks only (bench.py --real): train on the first N minibatches
        # and scale their time up to the full update, timed from the third
        # minibatch on (the first ones carry one-off allocation costs).
        bench_mb = int(os.environ.get("PPO_BENCH_MINIBATCHES") or 0)
        # Profiling only: PPO_TORCH_PROFILE=N prints torch's op table for N
        # minibatches (from the third), with PPO_BENCH_MINIBATCHES >= N + 2.
        prof_mb, tprof = int(os.environ.get("PPO_TORCH_PROFILE") or 0), None
        mb_total, mb_done, t_mb = cfg["epochs"] * -(-n // cfg["minibatch"]), 0, None
        for ep in range(cfg["epochs"]):
            if bench_mb and mb_done >= bench_mb:
                break
            perm_np = rng.permutation(n)
            perm_t = torch.from_numpy(perm_np).to(dev)
            for i in range(0, n, cfg["minibatch"]):
                if prof_mb:
                    if mb_done == 2:
                        tprof = torch.profiler.profile(activities=[torch.profiler.ProfilerActivity.CPU])
                        tprof.__enter__()
                    elif mb_done == 2 + prof_mb and tprof is not None:
                        tprof.__exit__(None, None, None)
                        say("torch profile of %d minibatches:\n%s" % (prof_mb, tprof.key_averages().table(sort_by="self_cpu_time_total", row_limit=25)), log)
                        tprof = None
                if bench_mb:
                    if mb_done == 2:
                        if dev.type == "cuda":
                            torch.cuda.synchronize()  # earlier minibatches may still be running
                        elif dev.type == "mps":
                            torch.mps.synchronize()
                        t_mb = time.time()
                    if mb_done >= bench_mb:
                        break
                    mb_done += 1
                rows = perm_np[i:i + cfg["minibatch"]]
                sl = perm_t[i:i + cfg["minibatch"]]
                lp, lmask, v, c, ax = fwd(rows, sl)
                new = lp.gather(1, act[sl][:, None])[:, 0]
                ratio = torch.exp(new - old_lp[sl])
                ent = -(lp.exp() * lp.masked_fill(~lmask, 0)).sum(1)
                ent = ent.mean() if keep is None else (ent * t_keep[sl]).sum() / t_keep[sl].sum().clamp(min=1)
                if searching:
                    # Cross-entropy to the search's improved policy (searched rows only).
                    tg = targets(rows, lp.shape[1])
                    w = hastgt[sl].float()
                    if aux_search:
                        w = w * (tg.max(1).values >= cfg["search_conf"]).float()
                    if cfg.get("search_target", "improved") == "argmax":
                        tg = torch.zeros_like(tg).scatter_(1, tg.argmax(1, keepdim=True), 1.0)
                    ce = -(tg * lp.masked_fill(~lmask, 0)).sum(1)
                    pl = (ce * w).sum() / w.sum().clamp(min=1)
                    kl_t = ((tg * (torch.log(tg.clamp(min=1e-12)) - lp.masked_fill(~lmask, 0))).sum(1) * w).sum() / w.sum().clamp(min=1)
                    if aux_search:
                        # PPO on every decision (the games are on-policy), search CE on top.
                        stats["sce"] = stats.get("sce", 0.0) + pl.item()
                        stats["sfrac"] = stats.get("sfrac", 0.0) + (w.sum() / len(rows)).item()
                        A = t_adv[sl]
                        obj = torch.min(ratio * A, ratio.clamp(1 - cfg["clip"], 1 + cfg["clip"]) * A)
                        pl = -obj.mean() + cfg["search_coef"] * pl
                else:
                    A = t_adv[sl]
                    obj = torch.min(ratio * A, ratio.clamp(1 - cfg["clip"], 1 + cfg["clip"]) * A)
                    if cfg.get("plan"):
                        # Forced moves are mostly bad, and each iteration would
                        # push them further down without limit (logits drift to
                        # -inf, then NaN). Stop pushing a move down once it is
                        # below 0.1%; it can still be learned upward.
                        obj = obj * ~((A < 0) & (new < LOGP_FLOOR))
                    pl = -obj.mean() if keep is None else -(obj * t_keep[sl]).sum() / t_keep[sl].sum().clamp(min=1)
                pm = present[sl].float()
                if vsep:
                    # Value heads on their own sample (window and holdout).
                    vl, pvl = value_losses(model, vpool, vstep, cfg["minibatch"], P_, lead_t)
                    vstep += 1
                else:
                    vl = (((c[:, :P_] - t_score[sl]) ** 2) * pm).sum() / pm.sum()
                    if lead_t:
                        vl = vl + (((c[:, P_:] - t_lead[sl]) ** 2) * pm).sum() / pm.sum()
                    pvl = (((v - t_score[sl]) ** 2) * pm).sum() / pm.sum()
                auxl = (((ax - t_aux[sl]) ** 2) * pm[:, :, None]).sum() / (pm.sum() * max(1, ax.shape[2]))
                loss = pl - (0.0 if searching and not aux_search else cfg["ent"]) * ent + cfg["vcoef"] * vl + cfg["pvcoef"] * pvl + cfg["auxcoef"] * auxl
                if not torch.isfinite(loss):
                    skipped += 1
                    continue
                opt.zero_grad(set_to_none=True)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
                opt.step()
                with torch.no_grad():
                    # PPO: drift from the collecting policy. Search: KL(target || policy).
                    kl_ = kl_t if searching and not aux_search else (old_lp[sl] - new).mean()
                    clip_ = ((ratio - 1).abs() > cfg["clip"]).float().mean()
                    dstats += torch.stack([pl.detach(), ent.detach(), vl.detach(), pvl.detach(), auxl.detach(),
                                           kl_.detach(), clip_]).float()
                    stats["k"] += 1
        for kk, v_ in zip(("pl", "ent", "vl", "pvl", "auxl", "kl", "clip"), dstats.tolist()):
            stats[kk] += v_
        prof.mark("train")
        ev_after = {}
        if vsep:
            if len(vpool["hold"]):
                # After the update: games the value heads trained on vs held out.
                model.eval()
                fit_s = rng.choice(vpool["fit"], size=min(len(vpool["fit"]), len(vpool["hold"])), replace=False)
                with torch.no_grad():
                    for name, rows_ in (("critic_ev_fit", fit_s), ("critic_ev_hold", vpool["hold"])):
                        vm_ = np.zeros(len(rows_), dtype=np.float32)
                        for i in range(0, len(rows_), 8192):
                            rr = rows_[i:i + 8192]
                            _, _, _, c_, _ = fwd(rr)
                            cn = c_.cpu().numpy()
                            vm_[i:i + len(rr)] = cn[:, P_] if lead_t else margin_rel(cn, b["n"][rr])
                        rm = real_m[rows_]
                        ev_after[name] = float(1.0 - np.var(rm - vm_) / max(np.var(rm), 1e-9))
            ev_after["value_rows"] = vpool["pool_rows"]
            if cfg.get("value_window", 1) > 1:
                vbuf.append(vpool["entry"])
                del vbuf[:-(cfg["value_window"] - 1)]
            del vpool
        if skipped:
            say(f"WARNING: skipped {skipped} minibatches with a non-finite loss", log)
        if not all(torch.isfinite(p_).all() for p_ in model.parameters()):
            # Never save broken weights: the last good state stays on disk.
            say(f"ERROR: non-finite weights after iteration {it + 1}; not saving, stopping", log)
            sys.exit(3)
        bench_extra = 0.0
        if bench_mb and t_mb is not None and mb_done > 2 and mb_total > mb_done:
            bench_extra = (time.time() - t_mb) / (mb_done - 2) * (mb_total - mb_done)
        k = max(1, stats.pop("k"))
        stats = {kk: v / k for kk, v in stats.items()}
        # Keep the game logs (small) before the state moves on.
        keep_logs(d, run / "games" / f"i{it:05d}.bin.zst")
        if pick:
            league.update(pick[0], coll.get("opp_seat_margin", 0.0), coll.get("opp_games", 0))
        it += 1
        if cfg.get("avg"):
            avg["n"] += 1
            f_ = 1.0 / min(avg["n"], cfg["avg"])
            with torch.no_grad():
                for k_, v_ in model.state_dict().items():
                    if v_.is_floating_point():
                        avg["w"][k_].lerp_(v_, f_)
                    else:
                        avg["w"][k_].copy_(v_)

        if sty:
            # Competence floor (DOMiNO-style): shrink a slot's lambda while it
            # plays too badly; let it recover to its start otherwise.
            for k in range(1, len(W)):
                if coll["style_seats"][k] >= 20:
                    bad = coll["style_margin"][k] < sty.get("floor", -8.0)
                    style_lam[k] = style_lam[k] * 0.8 if bad else min(lam0[k], style_lam[k] * 1.05)

        def save_state():
            atomic_torch_save({"model": {kk: v.detach().cpu() for kk, v in model.state_dict().items()},
                               "game": spec["game"], "arch": model.arch(), "opt": opt.state_dict(), "iter": it,
                               "rng": rng.bit_generator.state, "torch_rng": torch.get_rng_state(),
                               **({"life": life.state()} if life else {}),
                               **({"avg": {"n": avg["n"], "w": {kk: v.detach().cpu() for kk, v in avg["w"].items()}}} if cfg.get("avg") else {}),
                               **({"style_lambda": style_lam.tolist()} if sty else {})}, st_path)
            saved["it"] = it
        saved["fn"] = save_state
        # Every save_every iterations (and at the end): the state is tens of MB.
        if it % save_every == 0 or STOP["n"] or it >= total or (stop_at and time.time() >= stop_at) \
                or (run / "STOP").exists():
            save_state()

        if searching:
            # Keep this iteration's shards for the window; drop the one leaving it.
            gone = run / "iters" / f"i{it - cfg['window']:05d}"
            if gone.exists():
                shutil.rmtree(gone)
        else:
            if d.parent != run / "iters":
                last_bytes = dir_bytes(d)
            shutil.rmtree(d)
        prof.mark("save")
        # Statistics below describe this iteration's games only (the window's
        # last n_new rows).
        taken_all = legal_r.first(b["act"])[new_rows]
        kind = b["kind"][new_rows]
        score_new = b["score_rel"][new_rows]
        ent_k, real, v_m = ent_k[new_rows], real[new_rows], v_m[new_rows]
        ev = 1.0 - np.var(real - v_m) / max(np.var(real), 1e-9)
        n = n_new

        acts_main = kind == 0
        # Share of turn-level actions in each of the game's named action groups.
        taken = taken_all[acts_main]
        groups = {g: float(np.isin(taken, np.array(gids)).mean()) if len(taken) else 0.0
                  for g, gids in spec.get("action_groups", {}).items()}
        # Per kind of decision: how many a game, entropy, and the share that is
        # among the decisions steering the policy (--adv-keep).
        kinds = {}
        for k_, name in enumerate(spec.get("kind_names", [])):
            at = kind == k_
            if at.any():
                kinds[name] = {"per_game": round(float(at.sum()) / max(1, coll["games"]), 2), "ent": round(float(ent_k[at].mean()), 4),
                               "abs_adv": round(float(np.abs(advn[new_rows][at]).mean()), 3),
                               **({"kept": round(float(keep[new_rows][at].mean()), 3)} if keep is not None else {})}
        # Per named yes-or-no byte of the options (advice, passing): how many
        # decisions a game have it on some options but not all, and how often
        # the option taken then has it.
        flags = {}
        if afeat_r is not None and spec.get("action_flags"):
            cols = [c for _, c in spec["action_flags"]]
            on = b["afeat"][:, cols] != 0
            starts = np.concatenate([[0], np.cumsum(b["nlegal"])[:-1]])
            some = np.add.reduceat(on.astype(np.int64), starts, axis=0)
            hit = on[starts + b["act"]]
            open_ = (some > 0) & (some < b["nlegal"][:, None])
            for j, (name, _) in enumerate(spec["action_flags"]):
                o_ = open_[new_rows, j]
                if o_.any():
                    flags[name] = {"per_game": round(float(o_.sum()) / max(1, coll["games"]), 3), "taken": round(float(hit[new_rows, j][o_].mean()), 4)}
        prof.mark("stats")
        row = {"iter": it, "host": os.environ.get("TRAINCTL_MACHINE") or socket.gethostname(), "games": coll["games"], "records": n, "dec_per_game": n / max(1, coll["games"]),
               "mean_score": float(score_new[:, 0].mean()), "abs_margin": float(np.abs(real * scale).mean()),
               "critic_ev": float(ev), **ev_after, **qadv_stats,
               **({"adv_fallback": int(fallback)} if cfg.get("adv_fallback") is not None else {}),
               "ent_act": float(ent_k[acts_main].mean()) if acts_main.any() else 0.0,
               "ent_sub": float(ent_k[~acts_main].mean()) if (~acts_main).any() else 0.0,
               "parity_max_abs": parity, "lr": lr_at(it - 1), "collect_s": round(t1 - t0, 1),
               "update_s": round(time.time() - t1 + bench_extra, 1), "games_per_s": coll["games_per_s"],
               **({"update_scaled_from": f"{mb_done}/{mb_total} minibatches"} if bench_extra else {}),
               **({"phases": prof.out} if prof.on else {}), **({"inputs": fed} if fed else {}),
               **{kk: round(v, 5) for kk, v in stats.items()}, "groups": groups, "kinds": kinds, **({"flags": flags} if flags else {}),
               **{f"games_on_{kk}": vv for kk, vv in (coll.get("by_machine") or {}).items()},
               **{kk: coll[kk] for kk in ("opp_games", "opp_margin", "opp_seat_margin", "explore_games", "start_games") if coll.get(kk)},
               **({"league_opp": pick[0]} if pick else {}),
               **({"style_margin": [round(x, 2) for x in coll["style_margin"]],
                   "style_lambda": [round(float(x), 3) for x in style_lam]} if sty else {}),
               **({"plan_games": coll["plan_games"], "plan_forced": coll["plan_forced"],
                   "plan_margin": round(coll["plan_margin"], 2), "main_decisions": int(acts_main.sum())}
                  if cfg.get("plan") else {})}
        with open(run / "log.jsonl", "a") as f:
            f.write(json.dumps(row) + "\n")
        el = time.time() - t_start
        rate = (it - it_start) / max(el, 1e-9)
        eta = (total - it) / max(rate, 1e-9)
        if stop_at:
            eta = min(eta, max(0.0, stop_at - time.time()))
        status = {"run": run.name, "iter": it, "iters": total, "elapsed_s": el, "eta_s": eta, "stop_at": stop_at,
                  "first_start": cfg.setdefault("first_start", t_start),
                  "sec_per_iter": 1 / max(rate, 1e-9), "updated": time.strftime("%F %T"), "last": row}
        atomic_write(run / "status.json", json.dumps(status))
        tbar = bar(it, total) if not stop_at else bar(int(time.time() - cfg["first_start"]), int(stop_at - cfg["first_start"])) + f" (time; iteration {it})"
        say(f"{tbar}  {1 / max(rate, 1e-9):.0f}s/it  eta {hms(eta)}  "
            f"score {row['mean_score']:.1f} ent {row['ent_act']:.2f}/{row['ent_sub']:.2f} kl {stats['kl']:.4f} "
            f"ev {ev:.2f} parity {parity:.1e}", log)
        if parity > 1e-3:
            say(f"WARNING: Rust and PyTorch disagree on log-probs by {parity:.2e}", log)

        # Drop this iteration's arrays before the next games are played: a Mac's
        # GPU buffers come out of the memory the games need.
        obs = hid = base = act = present = t_score = t_aux = t_adv = old_lp = None
        legal_d = afeat_d = sp_d = hsp_d = legal_r = afeat_r = sp_r = hsp_r = tgt_r = hastgt = b = None
        if dev.type == "mps":
            torch.mps.empty_cache()

        # Before this iteration's eval exports the net: a reset changes it.
        if life:
            why = life.due(it)
            if why:
                tmp_net = run / "frozen" / "current.safetensors"
                tmp_net.parent.mkdir(exist_ok=True)
                export(model, tmp_net, f"ppo {run.name} iteration {it} (frozen)", it)
                name = life.freeze(it, tmp_net, why)
                tmp_net.unlink()
                src = cfg.get("reset_from") or cfg.get("init")
                if src:
                    model.load_state_dict(init_weights(src)[0], strict=False)
                    opt = torch.optim.Adam(model.parameters(), lr=lr_at(it))
                    if cfg.get("avg"):
                        avg = {"n": 0, "w": {k: v.detach().clone() for k, v in model.state_dict().items()}}
                save_state()
                say(f"froze {name} ({why['why']}, eval margin {why.get('margin', float('nan')):+.1f}); "
                    f"reset from {src or 'nothing (keeps training)'}", log)
        if it % cfg["eval_every"] == 0:
            enet = run / "nets" / f"i{it:05d}.safetensors"
            export(model, enet, f"ppo {run.name} iteration {it}", it)
            if cfg.get("avg"):
                enet = run / "nets-avg" / enet.name
                enet.parent.mkdir(exist_ok=True)
                export_avg(enet)
            run_arena(pinned, f"net:{enet}", resolve_spec(cfg["eval_vs"], run), cfg["eval_deals"], cfg["players"],
                      run / "eval" / eval_name(it, cfg["eval_vs"]), EVAL_THREADS, 7)
            panel = [p for p in PANEL if p < it and (run / "nets" / f"i{p:05d}.safetensors").exists()]
            if panel:
                pn = run / "nets" / f"i{panel[-1]:05d}.safetensors"
                run_arena(pinned, f"net:{enet}", f"net:{pn}", cfg["eval_deals"], cfg["players"],
                          run / "eval" / f"i{it:05d}-vs-i{panel[-1]:05d}.json", EVAL_THREADS, 8)
        # Keep only past-pool nets, eval nets and panel nets. Windows refuses to
        # delete a file another process has open (trainctl serving it to a
        # mirror, a watch room): leave it, and a later iteration's sweep takes it.
        for old in (run / "nets").glob("i*.safetensors"):
            j = int(old.stem[1:]) if old.stem[1:].isdigit() else None
            if j is None or j >= it or j % cfg["past_every"] == 0 or j % cfg["eval_every"] == 0 or j in PANEL:
                continue
            try:
                old.unlink()
            except PermissionError:
                pass
    if saved["fn"] is not None and saved["it"] != it:
        saved["fn"]()  # a stop between saves: keep what was trained
    say(f"stopped at iteration {it}", log)


if __name__ == "__main__":
    main()
