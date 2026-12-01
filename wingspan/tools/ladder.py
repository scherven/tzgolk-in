#!/usr/bin/env python3
"""The Wingspan self-play ladder: one generation per `step` (TRAINING.md §1).

    tools/ladder.py init   --run NAME [--players 4] [--sets core] [--sims 200] ...
    tools/ladder.py step   --run NAME        # advance exactly one generation
    tools/ladder.py report --run NAME        # print the ledger, run nothing
    tools/ladder.py config --run NAME --set key=value [...]
    tools/ladder.py rebuild --run NAME       # rebuild and re-pin the binaries

A generation g:
  1. self-play   replay/g{g-1}: `games` games by the current best agent
                 (gen 0: MCTS with random-playout values, no net yet)
  2. train       work/gen{g}: warm start from the newest net, on the newest
                 `window` records (newest replay dirs first)
  3. export      work/gen{g}/gen{g}.safetensors, checked against PyTorch
  4. arena       gen g vs the best agent (gating) and vs the fixed anchor
                 `mcts:SIMS:rollout` (absolute progress), same sims
  5. publish     nets/gen{g}.{safetensors,pt}, then one row in ledger.jsonl.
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
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent          # wingspan/
DATA = ROOT / "data"
RUNS = DATA / "runs"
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
}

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
        c = dict(DEFAULTS)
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

    def work(self, g: int) -> Path:
        return self.dir / "work" / gid(g)


def gid(g: int) -> str:
    return f"gen{g:04d}"


def net_spec(path: Path, c: dict) -> str:
    spec = f"mcts:{c['sims']}:{path}"
    return spec + (f",mix={c['mix']}" if c["mix"] > 0 else "")


def agent_spec(run: Run, who: str, c: dict) -> str:
    if who == "rollout":
        return f"mcts:{c['sims']}:rollout"
    return net_spec(run.net(who), c)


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
        src = ROOT / "target" / "release" / b
        tmp = run.bin / (b + ".tmp")
        shutil.copy2(src, tmp)
        os.replace(tmp, run.bin / b)
    say(f"ladder: pinned {', '.join(BINS)} in {run.bin}")


# ------------------------------------------------------------------ stages


def stage_selfplay(run: Run, c: dict, g: int, log: Path) -> None:
    k = g - 1
    rp = run.replay(k)
    want = c["bootstrap_games"] if k == 0 else c["games"]
    have = games_in(rp)
    best = run.best()
    if have >= want:
        say(f"[1/5] self-play  {rp.name}: {have}/{want} games, done")
        return
    say(f"[1/5] self-play  {rp.name}: {have}/{want} games by {best}")
    cmd = [run.bin / "selfplay", "--out", rp, "--games", want, "--agent", agent_spec(run, best, c),
           "--threads", threads(c), "--players", c["players"], "--sets", c["sets"],
           "--temp-moves", c["temp_moves"], "--full-prob", c["full_prob"],
           "--beta", c["beta"], "--temp", c["temp"], "--seed", 1000 + k]
    rc = run_child(cmd, log)
    if rc != 0 or games_in(rp) < want:
        raise RuntimeError(f"selfplay exited {rc} with {games_in(rp)}/{want} games")


def stage_train(run: Run, c: dict, g: int, py: str, log: Path) -> None:
    w = run.work(g)
    if (w / "final.pt").exists():
        say(f"[2/5] train      {gid(g)}: done")
        return
    dirs = [run.replay(k) for k in range(g - 1, -1, -1) if run.replay(k).is_dir()]
    prev = run.dir / "nets" / f"{gid(g - 1)}.pt"
    say(f"[2/5] train      {gid(g)} on {', '.join(d.name for d in dirs)}"
        + (f", warm start {prev.name}" if prev.exists() else ", fresh"))
    cmd = [py, TRAIN / "train.py", "--replay", *dirs, "--out", w, "--steps", c["steps"],
           "--batch", c["batch"], "--lr", c["lr"], "--wd", c["wd"],
           "--card-drop", c["card_drop"], "--value-weight", c["value_weight"], "--window", c["window"], "--width", c["width"],
           "--blocks", c["blocks"], "--beta", c["beta"], "--temp", c["temp"],
           "--threads", c["train_threads"], "--seed", g]
    if prev.exists():
        cmd += ["--init", prev]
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


def stage_arena(run: Run, c: dict, g: int, net: Path, log: Path) -> tuple[dict, dict | None]:
    w = run.work(g)
    best = run.best()
    cand = net_spec(net, c)
    say(f"[4/5] arena      {gid(g)} vs {best} ({c['arena_blocks']} blocks)")
    gate = arena(run, c, cand, agent_spec(run, best, c), c["arena_blocks"], w / "arena-best.jsonl", log, 77 + g)
    say(f"      vs {best}: {fmt(gate)}")
    anchor = None
    if c["anchor_blocks"] > 0 and best != "rollout":
        anchor = arena(run, c, cand, agent_spec(run, "rollout", c), c["anchor_blocks"],
                       w / "arena-anchor.jsonl", log, 5)
        say(f"      vs anchor rollout: {fmt(anchor)}")
    elif best == "rollout":
        anchor = gate
    return gate, anchor


def stage_publish(run: Run, c: dict, g: int, net: Path, gate: dict, anchor: dict | None) -> None:
    w = run.work(g)
    nets = run.dir / "nets"
    nets.mkdir(parents=True, exist_ok=True)
    for src, dst in ((net, nets / f"{gid(g)}.safetensors"), (w / "final.pt", nets / f"{gid(g)}.pt")):
        tmp = dst.with_name(dst.name + ".tmp")
        shutil.copy2(src, tmp)
        os.replace(tmp, dst)
    thr = 1.0 / c["players"] + c["gate_margin"]
    # A block with a failed game (an engine panic, logged by the arena) never
    # completes; up to 10% of such blocks are tolerated.
    nb = c["arena_blocks"]
    complete = gate["blocks_complete"] + gate.get("blocks_failed", 0) >= nb and gate["blocks_complete"] >= 0.9 * nb
    accepted = complete and gate["win_share"] >= thr
    losses = []
    lp = w / "loss.jsonl"
    if lp.exists():
        losses = [json.loads(l) for l in lp.read_text().splitlines() if l.strip()]
    row = {
        "gen": g, "when": time.strftime("%Y-%m-%d %H:%M:%S"), "best_before": run.best(),
        "accepted": accepted, "gate": gate, "anchor": anchor,
        "replay_games": games_in(run.replay(g - 1)),
        "loss_first": losses[0] if losses else None, "loss_last": losses[-1] if losses else None,
    }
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
        stage_train(run, c, g, py, log)
        net = stage_export(run, c, g, py, log)
        gate, anchor = stage_arena(run, c, g, net, log)
        stage_publish(run, c, g, net, gate, anchor)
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
            + f"| val pol {ll.get('val_policy', float('nan')):.3f} val v {ll.get('val_value', float('nan')):.3f}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["init", "step", "report", "config", "rebuild"])
    ap.add_argument("--run", default="core4")
    ap.add_argument("--set", action="append", default=[], help="key=value (init/config)")
    for k, v in DEFAULTS.items():
        ap.add_argument("--" + k.replace("_", "-"), type=type(v), default=None)
    a = ap.parse_args()
    ensure_data_dir()
    signal.signal(signal.SIGINT, _on_signal)
    signal.signal(signal.SIGTERM, _on_signal)
    run = Run(a.run)
    over = {k: getattr(a, k) for k in DEFAULTS if getattr(a, k) is not None}
    for kv in a.set:
        k, v = kv.split("=", 1)
        if k not in DEFAULTS:
            sys.exit(f"ladder: unknown key {k}")
        over[k] = type(DEFAULTS[k])(v)
    if a.cmd == "init":
        if run.cfg_path.exists():
            sys.exit(f"ladder: run {run.name} exists ({run.cfg_path}); use `config --set` to change it")
        c = dict(DEFAULTS)
        c.update(over)
        atomic_write(run.cfg_path, json.dumps(c, indent=2) + "\n")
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
        atomic_write(run.cfg_path, json.dumps(c, indent=2) + "\n")
        say(json.dumps(c, indent=2))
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
