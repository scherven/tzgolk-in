#!/usr/bin/env python3
"""The Wingspan self-play ladder: one generation per `step` (TRAINING.md §1).

    tools/ladder.py init   --run NAME [--players 4] [--sets core] [--sims 200] ...
    tools/ladder.py step   --run NAME        # advance exactly one generation
    tools/ladder.py report --run NAME        # print the ledger, run nothing
    tools/ladder.py config --run NAME --set key=value [...]
    tools/ladder.py rebuild --run NAME       # rebuild and re-pin the binaries

A generation g:
  1. self-play   replay/g{g-1}: `games` games by the current best agent
                 (gen 0: MCTS with random-playout values, no net yet);
                 value_only_games > 0: then replay/g{g-1}v, that many games
                 with --value-only K (TRAINING.md §1a)
  2. train       work/gen{g}: warm start from the newest net (warm_from=best:
                 the best net), on the newest `window` records (newest
                 replay dirs first); plan flags (TRAINING.md §1a) passed on
  3. export      work/gen{g}/gen{g}.safetensors, checked against PyTorch
  4. arena       gen g vs the best agent (gating) and vs the fixed anchor
                 `mcts:SIMS:rollout` (absolute progress), same sims;
                 gate=sprt: the gating arena runs in chunks until an SPRT
                 decides; panel=1: then tools/panel.py -> work/gen{g}/panel.json
  5. publish     nets/gen{g}.{safetensors,pt}, then one row in ledger.jsonl
                 (with the resolved config, provenance and what was trained on).
                 The ledger row is the commit: a generation without one is
                 redone from whatever of steps 1-4 is already on disk.

Every stage checks the disk and skips or resumes what is done, so an
interrupted step is finished by running the same command again. Ctrl-C (or
SIGTERM) is passed to the running child, which saves and exits; the ladder
then exits with 130. Nothing lives only in memory.

All data is under wingspan/data/ (a symlink to data.nosync/, which iCloud
does not sync).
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

sys.path.insert(0, str(Path(__file__).resolve().parent))
import explog  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent          # wingspan/
DATA = ROOT / "data"
# WINGSPAN_RUNS puts runs elsewhere (tests); default data/runs.
RUNS = Path(os.environ["WINGSPAN_RUNS"]) if os.environ.get("WINGSPAN_RUNS") else DATA / "runs"
TRAIN = ROOT / "train"
BINS = ("selfplay", "arena", "netcheck")

DEFAULTS = {
    "players": 4,
    "sets": "core",
    # Search and self-play.
    "sims": 200,             # full searches (recorded); fast ones use sims/4
    "full_prob": 0.5,        # playout-cap randomization
    "temp_moves": 40,        # decisions per game sampled by visit count
    "games": 3000,           # self-play games per generation
    "bootstrap_games": 6000, # gen-0 games (rollout MCTS, ~30 min)
    "beta": 0.3,             # utility = (1-beta)*win + beta*softmax(score/temp)
    "temp": 8.0,
    "mix": 0.5,              # net agents: leaf value = (1-mix)*net + mix*random playout
    # Training.
    "width": 256,
    "blocks": 4,
    "steps": 3000,           # training steps per generation
    "batch": 512,
    "lr": 3e-4,
    "wd": 1e-2,
    "card_drop": 0.5,        # training regularizer: hide this share of card rows
    "value_weight": 0.5,
    "window": 1_000_000,     # newest records trained on (~2.4 GB)
    "train_threads": 8,
    # Arena.
    "arena_blocks": 50,      # x players games vs the best agent
    "anchor_blocks": 25,     # vs the fixed rollout anchor (0 to skip)
    "gate_margin": 0.0,      # accept if win share >= 1/players + margin
    "threads": 0,            # 0 = all cores
    # IMPROVEMENT-PLAN.md flags (TRAINING.md §1a). Every default is the old
    # behaviour: a train.py flag is passed only when its key differs from it.
    "drop_mode": "plain",    # F1  --drop-mode plain|rescale|random
    "value_per_game": 0,     # V1a --value-per-game
    "value_positions": 0,    # V1a --value-positions K (0 = all)
    "early_floor": 0.25,     #     --early-floor
    "early_metric": "total", #     --early-metric total|per-head
    "val_games": 0,          #     --val-games N (0 = 2048 records, uid%20==0)
    "test_dir": "",          #     --test-dir DIR (held-out test split)
    "window_games": 0,       # F3  --window-games N (0 = `window` records)
    "reservoir": [],         # F3  --reservoir DIR (repeated)
    "reservoir_share": "",   # F3  "A:B": share A at gen 1 -> B after reservoir_decay_gens
    "reservoir_decay_gens": 10,
    "steps_per_record": 0.0, #     --steps-per-record R (0 = fixed `steps`)
    "warm_from": "newest",   # F4  newest | best
    "gate": "fixed",         # F4  fixed | sprt
    "sprt_p0": 0.25,
    "sprt_p1": 0.29,
    "sprt_max_blocks": 400,
    "sprt_chunk": 25,        # arena blocks per SPRT look
    "panel": 0,              #     1: tools/panel.py per generation -> ledger "panel"
    "panel_test_dir": "",
    "panel_blocks": 0,       #     0 = panel.py's default
    "panel_cmd": "",         #     (tests only) script run instead of tools/panel.py
    "keep_replay": 0,        #     1: train_forever never prunes replay dirs
}

# run-config key -> train.py flag; emitted only when the value differs from DEFAULTS.
TRAIN_FLAGS = {
    "drop_mode": "--drop-mode", "value_per_game": "--value-per-game", "value_positions": "--value-positions",
    "early_floor": "--early-floor", "early_metric": "--early-metric", "val_games": "--val-games",
    "test_dir": "--test-dir", "window_games": "--window-games", "steps_per_record": "--steps-per-record",
}


# Self-play plan keys (TRAINING.md §1a). Off by default, and kept out of
# config.json / the ledger's `config` unless set, so a run that sets none of
# them has exactly the old config, commands and ledger.
OPTIONAL = {
    "value_only_games": 0,   # V1b extra games/gen with --value-only K into replay/gNNNNv
    "value_only_k": 8,       #     --value-only K (value-only records per game)
    "value_only_sims": 16,   #     --fast-sims for those games (--full-prob 0)
    "opponent": "",          #     --opponent SPEC: "rollout", "prev" (previous accepted net) or an agent spec
    "opponent_prob": 0.2,    #     --opponent-prob P (only with `opponent`)
    "full_by_kind": 0,       # I6  1: --full-by-kind
    "full_prob_minor": "",   # I6  --full-prob-minor P
    "skip_confident": "",    # I6  --skip-confident X
    "policy_target": "",     # I5  --policy-target visits|improved
    "plan_eps": "",          #     --plan-eps E (net_opts planner=1): random plan with prob E per seat per round
    "explore_eps": "",       #     --explore-eps E: uniform step with prob E at actions/upgrades/brown offers
    "bootstrap_agent": "",   #     while no net is accepted, self-play and gate with this instead of the
                             #     rollout agent: "uniform" (mcts:SIMS:uniform, no playouts) or a spec;
                             #     the anchor stays the rollout agent
    "value_q": 0.0,          #     train.py --value-q Q: value target blends the search root value
    "fresh_steps": 0,        #     steps for a generation trained from scratch because the best
                             #     net's width/blocks differ from the config (0 = `steps`)
    "net_opts": "",          #     extra agent-spec options for every net agent (self-play, value-only,
                             #     gate, opponent "prev"), e.g. "blas=1,fastdet=1" (speed) or
                             #     Tier-2 keepers like "qnorm=1,f6=1"; the rollout bootstrap/anchor
                             #     agent is unchanged
}
SELFPLAY_OPTIONAL = dict(OPTIONAL)
# Training keys under the same rule (kept out of config.json / the ledger
# unless set; the train.py flag is passed only when set).
TRAIN_OPTIONAL = {
    "device": "cpu",         #     train.py --device cpu|mps (mps: Apple GPU)
    "train_prefetch": 0,     #     N: train.py --prefetch N (batches built ahead, N reader threads)
    "compress_replay": 1,    #     1: zstd-compress finished replay dirs to .wsz (train/wsz.py, ~40x); 0: keep .wsr
}
OPTIONAL.update(TRAIN_OPTIONAL)
ALL_KEYS = {**DEFAULTS, **OPTIONAL}


def stored(c: dict) -> dict:
    """The config as written to config.json / the ledger: optional keys only when set."""
    return {k: v for k, v in c.items() if k not in OPTIONAL or v != OPTIONAL[k]}


def parse_val(k: str, v: str):
    """A --set value, typed like the key's default (lists: comma-separated)."""
    d = ALL_KEYS[k]
    if isinstance(d, list):
        return [x for x in v.split(",") if x]
    return type(d)(v)

STOP = {"n": 0}
CHILD: dict = {"p": None}


def say(msg: str = "") -> None:
    print(msg, flush=True)


def _on_signal(sig, _frame):
    STOP["n"] += 1
    p = CHILD["p"]
    if p is not None and p.poll() is None:
        try:
            p.send_signal(signal.SIGINT if STOP["n"] == 1 else signal.SIGKILL)
        except ProcessLookupError:
            pass
    if STOP["n"] == 1:
        say(f"\nladder: signal {sig}; letting the current stage save and stop (again to kill)")


class Stopped(Exception):
    pass


def run_child(cmd: list[str], log: Path | None = None) -> int:
    """Run a child, tee its output to `log`, pass our signals to it."""
    if STOP["n"]:
        raise Stopped()
    say("  $ " + " ".join(str(c) for c in cmd))
    env = dict(os.environ, VECLIB_MAXIMUM_THREADS="1", PYTHONUNBUFFERED="1")
    with (log.open("a") if log else open(os.devnull, "w")) as lf:
        p = subprocess.Popen([str(c) for c in cmd], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             text=True, env=env, start_new_session=True)
        CHILD["p"] = p
        for line in p.stdout:
            sys.stdout.write("    " + line)
            sys.stdout.flush()
            lf.write(line)
            lf.flush()
        rc = p.wait()
        CHILD["p"] = None
    if STOP["n"] or rc == 130:
        raise Stopped()
    return rc


def atomic_write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + f".tmp{os.getpid()}")
    with tmp.open("w") as f:
        f.write(text)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, path)


def ensure_data_dir() -> None:
    """data -> data.nosync, so iCloud never syncs (or evicts) training data."""
    nosync = ROOT / "data.nosync"
    if not DATA.exists():
        nosync.mkdir(exist_ok=True)
        if DATA.is_symlink():
            DATA.unlink()
        DATA.symlink_to("data.nosync")
    real = DATA.resolve()
    if not real.name.endswith(".nosync") and not any(p.name.endswith(".nosync") for p in real.parents):
        sys.exit(f"ladder: {DATA} resolves to {real}, which iCloud may sync; it must live under a *.nosync dir")


def find_python() -> str:
    """An interpreter with torch, numpy and safetensors."""
    cands = []
    if os.environ.get("WINGSPAN_PYTHON"):
        cands.append(os.environ["WINGSPAN_PYTHON"])
    cands.append(str(TRAIN / ".venv" / "bin" / "python"))
    # The Tzolk'in venv (read-only reuse), in this checkout or the main one.
    cands.append(str(ROOT.parent / "rs" / "train" / ".venv" / "bin" / "python"))
    try:
        common = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--git-common-dir"],
                                capture_output=True, text=True).stdout.strip()
        if common:
            main = (ROOT / common).resolve().parent if not Path(common).is_absolute() else Path(common).parent
            cands.append(str(main / "rs" / "train" / ".venv" / "bin" / "python"))
    except OSError:
        pass
    cands += ["python3"]
    for c in cands:
        exe = shutil.which(c) or (c if Path(c).is_file() else None)
        if not exe:
            continue
        r = subprocess.run([exe, "-c", "import torch, numpy, safetensors"], capture_output=True)
        if r.returncode == 0:
            return exe
    sys.exit("ladder: no python with torch+numpy+safetensors. Create one:\n"
             f"  python3 -m venv {TRAIN/'.venv'} && {TRAIN/'.venv'/'bin'/'pip'} install -r {TRAIN/'requirements.txt'}")


# ------------------------------------------------------------------ run state


class Run:
    def __init__(self, name: str):
        self.name = name
        self.dir = RUNS / name
        self.cfg_path = self.dir / "config.json"
        self.ledger = self.dir / "ledger.jsonl"
        self.bin = self.dir / "bin"

    def cfg(self) -> dict:
        if not self.cfg_path.exists():
            sys.exit(f"ladder: no run {self.name!r} ({self.cfg_path}); create it with `ladder.py init --run {self.name}`")
        c = dict(ALL_KEYS)
        c.update(json.loads(self.cfg_path.read_text()))
        return c

    def rows(self) -> list[dict]:
        out = []
        if self.ledger.exists():
            for line in self.ledger.read_text().splitlines():
                try:
                    out.append(json.loads(line))
                except json.JSONDecodeError:
                    pass   # a torn last line from a crash: ignored, the gen is redone
        return out

    def last_gen(self) -> int:
        return max((r["gen"] for r in self.rows()), default=0)

    def best(self) -> str:
        """'rollout' or 'gen0007': the newest accepted generation."""
        b = "rollout"
        for r in self.rows():
            if r.get("accepted"):
                b = gid(r["gen"])
        return b

    def net(self, g: str) -> Path:
        return self.dir / "nets" / f"{g}.safetensors"

    def replay(self, k: int) -> Path:
        return self.dir / "replay" / f"g{k:04d}"

    def replay_v(self, k: int) -> Path:
        """value_only_games: generation k's value-only games."""
        return self.dir / "replay" / f"g{k:04d}v"

    def prev_accepted(self) -> str:
        """The accepted generation before the current best ('rollout' if none)."""
        acc = [gid(r["gen"]) for r in self.rows() if r.get("accepted")]
        return acc[-2] if len(acc) >= 2 else "rollout"

    def work(self, g: int) -> Path:
        return self.dir / "work" / gid(g)


def gid(g: int) -> str:
    return f"gen{g:04d}"


def net_spec(path: Path, c: dict) -> str:
    spec = f"mcts:{c['sims']}:{path}"
    spec += f",mix={c['mix']}" if c["mix"] > 0 else ""
    opts = str(c.get("net_opts", "")).strip(", ")
    return spec + (f",{opts}" if opts else "")


def agent_spec(run: Run, who: str, c: dict) -> str:
    if who == "rollout":
        return f"mcts:{c['sims']}:rollout"
    return net_spec(run.net(who), c)


def best_spec(run: Run, who: str, c: dict) -> str:
    """The agent that self-plays and is gated against: `who`'s, except that
    with `bootstrap_agent` set the rollout agent's place (no net accepted yet)
    goes to the bootstrap agent."""
    b = str(c.get("bootstrap_agent") or "")
    if who == "rollout" and b:
        return f"mcts:{c['sims']}:uniform" if b == "uniform" else b
    return agent_spec(run, who, c)


def threads(c: dict) -> int:
    return c["threads"] or os.cpu_count() or 4


def games_in(replay: Path) -> int:
    try:
        return int(json.loads((replay / "progress.json").read_text()).get("games", 0))
    except (OSError, ValueError):
        return 0


def build_and_pin(run: Run) -> None:
    say("ladder: building release binaries")
    r = subprocess.run(["cargo", "build", "--release", "--manifest-path", str(ROOT / "Cargo.toml"),
                        *sum((["--bin", b] for b in BINS), [])])
    if r.returncode != 0:
        sys.exit("ladder: cargo build failed")
    run.bin.mkdir(parents=True, exist_ok=True)
    for b in BINS:
        # CARGO_TARGET_DIR (honoured by cargo above) lets a new run be built
        # without touching target/release while another run uses it.
        src = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "release" / b
        tmp = run.bin / (b + ".tmp")
        shutil.copy2(src, tmp)
        os.replace(tmp, run.bin / b)
    say(f"ladder: pinned {', '.join(BINS)} in {run.bin}")


# ------------------------------------------------------------------ stages


def opponent_spec(run: Run, c: dict) -> str | None:
    """`opponent`: "rollout", "prev" (the accepted net before the best; the
    rollout agent if there is none) or a literal agent spec."""
    o = str(c.get("opponent") or "")
    if not o:
        return None
    if o == "rollout":
        return agent_spec(run, "rollout", c)
    if o == "prev":
        return agent_spec(run, run.prev_accepted(), c)
    return o


def selfplay_extra(run: Run, c: dict) -> list:
    """Self-play plan flags, each only when its key is set (TRAINING.md §1a)."""
    out: list = []
    opp = opponent_spec(run, c)
    if opp is not None:
        out += ["--opponent", opp, "--opponent-prob", c["opponent_prob"]]
    if c.get("full_by_kind"):
        out += ["--full-by-kind"]
    if str(c.get("full_prob_minor", "")) != "":
        out += ["--full-prob-minor", c["full_prob_minor"]]
    if str(c.get("skip_confident", "")) != "":
        out += ["--skip-confident", c["skip_confident"]]
    if str(c.get("policy_target", "")) != "":
        out += ["--policy-target", c["policy_target"]]
    if str(c.get("plan_eps", "")) != "":
        out += ["--plan-eps", c["plan_eps"]]
    if str(c.get("explore_eps", "")) != "":
        out += ["--explore-eps", c["explore_eps"]]
    return out


def selfplay_cmds(run: Run, c: dict, g: int) -> list[tuple[str, Path, int, list]]:
    """(stage, replay dir, games wanted, command) for generation g's self-play:
    the main games, then (value_only_games > 0) the value-only games."""
    k = g - 1
    rp = run.replay(k)
    want = c["bootstrap_games"] if k == 0 else c["games"]
    best = run.best()
    cmd = [run.bin / "selfplay", "--out", rp, "--games", want, "--agent", best_spec(run, best, c),
           "--threads", threads(c), "--players", c["players"], "--sets", c["sets"],
           "--temp-moves", c["temp_moves"], "--full-prob", c["full_prob"],
           "--beta", c["beta"], "--temp", c["temp"], "--seed", 1000 + k] + selfplay_extra(run, c)
    out = [("main", rp, want, cmd)]
    if int(c.get("value_only_games") or 0) > 0:
        rv = run.replay_v(k)
        nv = int(c["value_only_games"])
        out.append(("value-only", rv, nv,
                    [run.bin / "selfplay", "--out", rv, "--games", nv, "--agent", best_spec(run, best, c),
                     "--threads", threads(c), "--players", c["players"], "--sets", c["sets"],
                     "--temp-moves", c["temp_moves"], "--full-prob", 0, "--fast-sims", c["value_only_sims"],
                     "--value-only", c["value_only_k"],
                     "--beta", c["beta"], "--temp", c["temp"], "--seed", 500_000 + k]))
    return out


def stage_selfplay(run: Run, c: dict, g: int, log: Path) -> None:
    best = run.best()
    cmds = selfplay_cmds(run, c, g)
    if any(c.get(key) != v for key, v in SELFPLAY_OPTIONAL.items()):
        # Record what the new keys resolved to (opponent "prev" names a net).
        atomic_write(run.work(g) / "selfplay_cmd.json",
                     json.dumps([{"stage": s, "dir": str(d), "games": n, "cmd": [str(x) for x in cmd]}
                                 for s, d, n, cmd in cmds], indent=1) + "\n")
    for stage, rp, want, cmd in cmds:
        have = games_in(rp)
        tag = "[1/5] self-play " if stage == "main" else "[1b]  value-only"
        if have >= want:
            say(f"{tag} {rp.name}: {have}/{want} games, done")
            continue
        say(f"{tag} {rp.name}: {have}/{want} games by {best}")
        rc = run_child(cmd, log)
        if rc != 0 or games_in(rp) < want:
            raise RuntimeError(f"selfplay exited {rc} with {games_in(rp)}/{want} games")


def reservoir_share(c: dict, g: int) -> float | None:
    """F3: "A:B" decays linearly from A at gen 1 to B at gen 1+reservoir_decay_gens; "X" is constant."""
    rs = str(c.get("reservoir_share") or "")
    if not rs:
        return None
    a, _, b = rs.partition(":")
    a = float(a)
    b = float(b) if b else a
    n = max(1, int(c["reservoir_decay_gens"]))
    t = min(1.0, max(0, g - 1) / n)
    return round(a + (b - a) * t, 6)


def warm_start(run: Run, c: dict, g: int) -> Path | None:
    """newest: the previous generation's net (accepted or not, the old rule);
    best: the current best net (F4), fresh while the best is the rollout agent."""
    if c["warm_from"] == "best":
        b = run.best()
        p = None if b == "rollout" else run.dir / "nets" / f"{b}.pt"
    elif c["warm_from"] == "newest":
        p = run.dir / "nets" / f"{gid(g - 1)}.pt"
    else:
        raise ValueError(f"warm_from must be newest|best, not {c['warm_from']!r}")
    if p is None or not p.exists():
        return None
    # A best net of another shape (width/blocks changed in the config) cannot
    # warm-start this one: train from scratch on the replay window instead.
    for r in run.rows():
        if p.stem == gid(r["gen"]):
            rc = r.get("config") or {}
            if (rc.get("width"), rc.get("blocks")) != (c["width"], c["blocks"]):
                return None
    return p


def train_cmd(run: Run, c: dict, g: int, py: str) -> tuple[list, dict]:
    """The train.py command and what it trains on (recorded in the ledger)."""
    w = run.work(g)
    # Newest first; a generation's value-only games (replay/gNNNNv, only with
    # value_only_games) right after its main games.
    dirs = [d for k in range(g - 1, -1, -1) for d in (run.replay(k), run.replay_v(k)) if d.is_dir()]
    prev = warm_start(run, c, g)
    steps = c["fresh_steps"] if prev is None and g > 1 and c["fresh_steps"] > 0 else c["steps"]
    cmd = [py, TRAIN / "train.py", "--replay", *dirs, "--out", w, "--steps", steps,
           "--batch", c["batch"], "--lr", c["lr"], "--wd", c["wd"],
           "--card-drop", c["card_drop"], "--value-weight", c["value_weight"], "--window", c["window"], "--width", c["width"],
           "--blocks", c["blocks"], "--beta", c["beta"], "--temp", c["temp"],
           "--threads", c["train_threads"], "--seed", g]
    if prev is not None:
        cmd += ["--init", prev]
    # Plan flags, only when set away from their default (old commands unchanged).
    for k, flag in TRAIN_FLAGS.items():
        if c[k] != DEFAULTS[k]:
            cmd += [flag, c[k]]
    if c["device"] != TRAIN_OPTIONAL["device"]:
        cmd += ["--device", c["device"]]
    if c["train_prefetch"] != TRAIN_OPTIONAL["train_prefetch"]:
        cmd += ["--prefetch", c["train_prefetch"]]
    if c["value_q"] > 0:
        cmd += ["--value-q", c["value_q"]]
    share = reservoir_share(c, g)
    if c["reservoir"]:
        for d in c["reservoir"]:
            cmd += ["--reservoir", d]
        if share is not None:
            cmd += ["--reservoir-share", share]
    info = {"cmd": [str(x) for x in cmd], "replay": [str(d) for d in dirs],
            "replay_games": {d.name: games_in(d) for d in dirs},
            "init": str(prev) if prev else None, "warm_from": c["warm_from"],
            "reservoir": [str(d) for d in c["reservoir"]], "reservoir_share": share if c["reservoir"] else None}
    return cmd, info


def stage_compress(run: Run, c: dict, g: int, py: str, log: Path) -> None:
    """Compress replay dirs that nothing writes or reads raw any more: all but
    replay/g{g-1} (self-play just wrote it; parity.py and netcheck read its
    .wsr after training). Training reads .wsr and .wsz alike. Idempotent; a
    failure is logged and leaves the .wsr in place (it never stops the run)."""
    if not c.get("compress_replay"):
        return
    dirs = [d for k in range(g - 2, -1, -1) for d in (run.replay(k), run.replay_v(k))
            if d.is_dir() and any(d.glob("*.wsr"))]
    if not dirs:
        return
    say(f"[2/5] compress   {', '.join(d.name for d in dirs)}")
    if run_child([py, TRAIN / "wsz.py", *dirs], log) != 0:
        say("compress: wsz.py failed (see the log); those dirs stay uncompressed")


def stage_train(run: Run, c: dict, g: int, py: str, log: Path) -> None:
    w = run.work(g)
    if (w / "final.pt").exists():
        say(f"[2/5] train      {gid(g)}: done")
        return
    cmd, info = train_cmd(run, c, g, py)
    prev = info["init"]
    say(f"[2/5] train      {gid(g)} on {', '.join(Path(d).name for d in info['replay'])}"
        + (f", warm start {Path(prev).name}" if prev else ", fresh"))
    atomic_write(w / "train_cmd.json", json.dumps(info, indent=1) + "\n")
    rc = run_child(cmd, log)
    if rc != 0 or not (w / "final.pt").exists():
        raise RuntimeError(f"train exited {rc}")


def stage_export(run: Run, c: dict, g: int, py: str, log: Path) -> Path:
    w = run.work(g)
    net = w / f"{gid(g)}.safetensors"
    ok = w / "parity.ok"
    if net.exists() and ok.exists():
        say(f"[3/5] export     {net.name}: done")
        return net
    say(f"[3/5] export     {net.name}")
    if run_child([py, TRAIN / "export.py", w / "final.pt", net, "--note", f"{run.name} {gid(g)}"], log) != 0:
        raise RuntimeError("export failed")
    rc = run_child([py, TRAIN / "parity.py", w / "final.pt", net, run.replay(g - 1), "--k", 64,
                    "--netcheck", run.bin / "netcheck"], log)
    if rc != 0:
        raise RuntimeError("Rust and PyTorch disagree on the exported net (parity.py)")
    atomic_write(ok, "ok\n")
    return net


def arena(run: Run, c: dict, cand: str, base: str, blocks: int, out: Path, log: Path, seed: int) -> dict:
    summ = out.with_suffix(".summary.json")
    if summ.exists():
        s = json.loads(summ.read_text())
        if (s.get("blocks_complete", 0) + s.get("blocks_failed", 0) >= blocks
                and s.get("candidate") == cand and s.get("baseline") == base):
            return s
    rc = run_child([run.bin / "arena", "--candidate", cand, "--baseline", base, "--blocks", blocks,
                    "--players", c["players"], "--sets", c["sets"], "--threads", threads(c),
                    "--seed", seed, "--beta", c["beta"], "--temp", c["temp"], "--out", out], log)
    if rc != 0:
        raise RuntimeError(f"arena exited {rc}")
    return json.loads(summ.read_text())


def fmt(s: dict) -> str:
    # The arena writes NaN / infinity (too few complete blocks) as null.
    g = {k: (float("nan") if v is None else v) for k, v in s.items()}
    return (f"win {g['win_share']:.3f}±{g['win_share_ci95']:.3f} (null {g['win_null']:.2f}), "
            f"centred {g['centred_score']:+.2f}±{g['centred_score_ci95']:.2f}, "
            f"score {g['candidate_mean_score']:.1f} vs table {g['table_mean_score']:.1f}")


def block_means(out: Path, cand: str, base: str, players: int, below: int) -> list[float]:
    """The candidate's win share per complete block (blocks < `below`), in block order."""
    per: dict[int, dict[int, float]] = {}
    try:
        lines = out.read_text().splitlines()
    except OSError:
        lines = []
    for line in lines:
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("candidate") != cand or r.get("baseline") != base or r.get("block", below) >= below:
            continue
        per.setdefault(r["block"], {})[r["seat"]] = r["win"][r["seat"]]
    return [sum(v.values()) / players for b, v in sorted(per.items()) if len(v) == players]


SPRT_ALPHA = SPRT_BETA = 0.05
SPRT_SD_FLOOR = 0.02


def sprt_look(xs: list[float], p0: float, p1: float) -> dict:
    """Normal-approximation SPRT on per-block mean win shares (TRAINING.md §1a).

    Block means x_i ~ N(mu, s^2), s = the observed SD of the block means
    (floored at SPRT_SD_FLOOR); H0 mu = p0 vs H1 mu = p1. Log likelihood ratio
    LLR = (p1-p0)/s^2 * sum(x_i - (p0+p1)/2); accept H1 at LLR >= ln((1-b)/a),
    accept H0 at LLR <= ln(b/(1-a)), a = b = 0.05 (Wald bounds +-2.94). Looks
    are taken once per arena chunk, which only makes the test a little
    conservative."""
    n = len(xs)
    hi = math.log((1 - SPRT_BETA) / SPRT_ALPHA)
    lo = math.log(SPRT_BETA / (1 - SPRT_ALPHA))
    if n < 2:
        return {"blocks": n, "mean": xs[0] if xs else None, "sd": None, "llr": 0.0, "lo": lo, "hi": hi, "decision": None}
    m = sum(xs) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
    s = max(sd, SPRT_SD_FLOOR)
    llr = (p1 - p0) / s ** 2 * sum(x - (p0 + p1) / 2 for x in xs)
    d = "accept" if llr >= hi else "reject" if llr <= lo else None
    return {"blocks": n, "mean": m, "sd": sd, "llr": llr, "lo": lo, "hi": hi, "decision": d}


def sprt_gate(run: Run, c: dict, g: int, cand: str, base: str, out: Path, log: Path, seed: int) -> tuple[dict, dict]:
    """F4: play the gating arena in chunks of `sprt_chunk` blocks (the arena
    resumes from its jsonl) until the SPRT decides or `sprt_max_blocks`; at
    the cap, accept iff the mean block win share > p0."""
    p0, p1, cap, ch = c["sprt_p0"], c["sprt_p1"], c["sprt_max_blocks"], max(1, c["sprt_chunk"])
    trace = []
    nb = min(ch, cap)
    while True:
        s = arena(run, c, cand, base, nb, out, log, seed)
        look = sprt_look(block_means(out, cand, base, c["players"], nb), p0, p1)
        look["blocks_played"] = nb
        trace.append(look)
        say(f"      sprt @ {nb} blocks: mean {look['mean'] if look['mean'] is None else round(look['mean'], 3)}"
            f" llr {look['llr']:+.2f} in [{look['lo']:.2f}, {look['hi']:.2f}] -> {look['decision'] or 'continue'}")
        if look["decision"]:
            accept, why = look["decision"] == "accept", "sprt"
            break
        if nb >= cap:
            accept, why = look["mean"] is not None and look["mean"] > p0, "max_blocks"
            break
        nb = min(nb + ch, cap)
    res = {"p0": p0, "p1": p1, "alpha": SPRT_ALPHA, "beta": SPRT_BETA, "max_blocks": cap, "chunk": ch,
           "method": "normal-approx SPRT on block mean win share, observed SD", "accept": accept,
           "decided_by": why, "blocks": nb, "trace": trace}
    atomic_write(run.work(g) / "sprt.json", json.dumps(res, indent=1) + "\n")
    return s, res


def stage_arena(run: Run, c: dict, g: int, net: Path, log: Path) -> tuple[dict, dict | None, dict | None]:
    w = run.work(g)
    best = run.best()
    cand = net_spec(net, c)
    sprt = None
    if c["gate"] == "sprt":
        say(f"[4/5] arena      {gid(g)} vs {best} (SPRT {c['sprt_p0']} vs {c['sprt_p1']}, <= {c['sprt_max_blocks']} blocks)")
        gate, sprt = sprt_gate(run, c, g, cand, best_spec(run, best, c), w / "arena-best.jsonl", log, 77 + g)
    elif c["gate"] == "fixed":
        say(f"[4/5] arena      {gid(g)} vs {best} ({c['arena_blocks']} blocks)")
        gate = arena(run, c, cand, best_spec(run, best, c), c["arena_blocks"], w / "arena-best.jsonl", log, 77 + g)
    else:
        raise ValueError(f"gate must be fixed|sprt, not {c['gate']!r}")
    say(f"      vs {best}: {fmt(gate)}")
    anchor = None
    if c["anchor_blocks"] > 0 and (best != "rollout" or c.get("bootstrap_agent")):
        anchor = arena(run, c, cand, agent_spec(run, "rollout", c), c["anchor_blocks"],
                       w / "arena-anchor.jsonl", log, 5)
        say(f"      vs anchor rollout: {fmt(anchor)}")
    elif best == "rollout":
        anchor = gate
    return gate, anchor, sprt


def stage_panel(run: Run, c: dict, g: int, net: Path, py: str, log: Path) -> dict | None:
    """panel=1: tools/panel.py (held-out test losses, vs random, vs the previous gen) -> work/genN/panel.json."""
    if not c["panel"]:
        return None
    w = run.work(g)
    out = w / "panel.json"
    if out.exists():
        say(f"[4b]  panel      {gid(g)}: done")
        return json.loads(out.read_text())
    if not c["panel_test_dir"]:
        raise RuntimeError("panel=1 needs panel_test_dir")
    script = c["panel_cmd"] or ROOT / "tools" / "panel.py"
    cmd = [py, script, "--pt", w / "final.pt", "--net", net, "--test-dir", c["panel_test_dir"], "--out", out]
    prev = run.net(gid(g - 1))
    if prev.exists():
        cmd += ["--prev-net", prev]
    if c["panel_blocks"]:
        cmd += ["--blocks", c["panel_blocks"]]
    cmd += ["--threads", threads(c)]
    say(f"[4b]  panel      {gid(g)}")
    rc = run_child(cmd, log)
    if rc != 0 or not out.exists():
        raise RuntimeError(f"panel exited {rc}")
    return json.loads(out.read_text())


def stage_publish(run: Run, c: dict, g: int, net: Path, gate: dict, anchor: dict | None,
                  sprt: dict | None = None, panel: dict | None = None) -> None:
    w = run.work(g)
    nets = run.dir / "nets"
    nets.mkdir(parents=True, exist_ok=True)
    for src, dst in ((net, nets / f"{gid(g)}.safetensors"), (w / "final.pt", nets / f"{gid(g)}.pt")):
        tmp = dst.with_name(dst.name + ".tmp")
        shutil.copy2(src, tmp)
        os.replace(tmp, dst)
    thr = 1.0 / c["players"] + c["gate_margin"]
    if sprt is not None:
        accepted = bool(sprt["accept"])
    else:
        # A block with a failed game (an engine panic, logged by the arena) never
        # completes; up to 10% of such blocks are tolerated.
        nb = c["arena_blocks"]
        complete = gate["blocks_complete"] + gate.get("blocks_failed", 0) >= nb and gate["blocks_complete"] >= 0.9 * nb
        accepted = complete and gate["win_share"] >= thr
    losses = []
    lp = w / "loss.jsonl"
    if lp.exists():
        losses = [json.loads(l) for l in lp.read_text().splitlines() if l.strip()]
    prov = explog.provenance()
    # explog's git() strips the output, which eats the first dirty path's first
    # character; recompute the list unstripped.
    try:
        st = subprocess.run(["git", "status", "--porcelain", "--", "src", "train", "tools"], cwd=ROOT,
                            capture_output=True, text=True, check=True).stdout
        prov["dirty"] = [l[3:] for l in st.splitlines() if l.strip()]
    except (OSError, subprocess.CalledProcessError):
        pass
    prov["pinned_bin_sha256"] = {b: explog.sha256(run.bin / b) for b in BINS}
    tinfo = None
    try:
        tinfo = json.loads((w / "train_cmd.json").read_text())
    except (OSError, ValueError):
        pass
    row = {
        "gen": g, "when": time.strftime("%Y-%m-%d %H:%M:%S"), "best_before": run.best(),
        "accepted": accepted, "gate": gate, "anchor": anchor,
        "replay_games": games_in(run.replay(g - 1)),
        "loss_first": losses[0] if losses else None, "loss_last": losses[-1] if losses else None,
        "gate_mode": c["gate"], "sprt": sprt, "panel": panel, "train": tinfo,
        "config": stored(c), "provenance": prov,
    }
    try:
        # Only with a self-play plan key set (stage_selfplay writes it then).
        row["selfplay"] = json.loads((w / "selfplay_cmd.json").read_text())
        row["value_only_games"] = games_in(run.replay_v(g - 1))
    except (OSError, ValueError):
        pass
    with run.ledger.open("a") as f:
        f.write(json.dumps(row) + "\n")
        f.flush()
        os.fsync(f.fileno())
    # The optimizer state is only needed to resume an unfinished training.
    (w / "train_state.pt").unlink(missing_ok=True)
    say(f"[5/5] publish    {gid(g)}: {'ACCEPTED, new best' if accepted else 'rejected, best stays ' + row['best_before']}")


def step(run: Run) -> int:
    c = run.cfg()
    if not (run.bin / "selfplay").exists():
        build_and_pin(run)
    py = find_python()
    g = run.last_gen() + 1
    run.work(g).mkdir(parents=True, exist_ok=True)
    log = run.work(g) / "ladder.log"
    say(f"ladder: run {run.name}, building {gid(g)} (best so far: {run.best()})")
    t0 = time.time()
    try:
        stage_selfplay(run, c, g, log)
        stage_compress(run, c, g, py, log)
        stage_train(run, c, g, py, log)
        net = stage_export(run, c, g, py, log)
        gate, anchor, sprt = stage_arena(run, c, g, net, log)
        panel = stage_panel(run, c, g, net, py, log)
        stage_publish(run, c, g, net, gate, anchor, sprt, panel)
    except Stopped:
        say("ladder: stopped; rerun the same command to resume")
        return 130
    say(f"ladder: {gid(g)} finished in {(time.time() - t0)/60:.1f} min")
    return 0


def report(run: Run) -> None:
    rows = run.rows()
    say(f"run {run.name}: {len(rows)} generations, best {run.best()}")
    for r in rows:
        g, a = r["gate"], r.get("anchor")
        ll = r.get("loss_last") or {}
        say(f"  {gid(r['gen'])}  {'*' if r['accepted'] else ' '} vs {r['best_before']:<9} "
            f"win {g['win_share']:.3f}±{g['win_share_ci95']:.3f}  "
            + (f"| vs rollout win {a['win_share']:.3f} centred {a['centred_score']:+.1f}  " if a else "")
            + f"| val pol {ll.get('val_policy', float('nan')):.3f} val v {ll.get('val_value', float('nan')):.3f}"
            + (f"  | sprt {r['sprt']['decided_by']} @ {r['sprt']['blocks']} blocks" if r.get("sprt") else ""))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["init", "step", "report", "config", "rebuild"])
    ap.add_argument("--run", default="core4")
    ap.add_argument("--set", action="append", default=[], help="key=value (init/config)")
    for k in ALL_KEYS:
        ap.add_argument("--" + k.replace("_", "-"), type=str, default=None)
    a = ap.parse_args()
    ensure_data_dir()
    signal.signal(signal.SIGINT, _on_signal)
    signal.signal(signal.SIGTERM, _on_signal)
    run = Run(a.run)
    over = {k: parse_val(k, getattr(a, k)) for k in ALL_KEYS if getattr(a, k) is not None}
    for kv in a.set:
        k, v = kv.split("=", 1)
        if k not in ALL_KEYS:
            sys.exit(f"ladder: unknown key {k}")
        over[k] = parse_val(k, v)
    for k, ok in (("warm_from", ("newest", "best")), ("gate", ("fixed", "sprt")),
                  ("drop_mode", ("plain", "rescale", "random")), ("early_metric", ("total", "per-head")),
                  ("policy_target", ("", "visits", "improved")), ("device", ("cpu", "mps"))):
        if k in over and over[k] not in ok:
            sys.exit(f"ladder: {k} must be one of {'|'.join(ok)}, not {over[k]!r}")
    if a.cmd == "init":
        if run.cfg_path.exists():
            sys.exit(f"ladder: run {run.name} exists ({run.cfg_path}); use `config --set` to change it")
        c = dict(DEFAULTS)
        c.update(over)
        # The SPRT defaults (0.25 vs 0.29) are for 4 players; equal strength is
        # 1/players. c2a ran gens 1-5 at 2 players with 0.25 vs 0.29, which
        # accepts any candidate that is not far worse than the best.
        if c["players"] != 4 and "sprt_p0" not in over and "sprt_p1" not in over:
            c["sprt_p0"] = round(1.0 / c["players"], 4)
            c["sprt_p1"] = round(c["sprt_p0"] + (0.05 if c["players"] < 4 else 0.03), 4)
        atomic_write(run.cfg_path, json.dumps(stored(c), indent=2) + "\n")
        build_and_pin(run)
        # The engine decides which sets exist and are implemented (Config.sets).
        chk = subprocess.run([str(run.bin / "selfplay"), "--check-sets", c["sets"]], capture_output=True, text=True)
        if chk.returncode != 0:
            shutil.rmtree(run.dir, ignore_errors=True)
            sys.exit(f"ladder: bad --sets {c['sets']!r}: {chk.stderr.strip()}")
        say(f"ladder: created run {run.name} at {run.dir} (sets {chk.stdout.strip()})")
        return 0
    if a.cmd == "config":
        c = run.cfg()
        c.update(over)
        atomic_write(run.cfg_path, json.dumps(stored(c), indent=2) + "\n")
        say(json.dumps(stored(c), indent=2))
        return 0
    if a.cmd == "rebuild":
        build_and_pin(run)
        return 0
    if a.cmd == "report":
        report(run)
        return 0
    return step(run)


if __name__ == "__main__":
    sys.exit(main())
