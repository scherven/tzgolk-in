#!/usr/bin/env python3
"""Tier-1 offline experiments in plan order (IMPROVEMENT-PLAN.md §3 step 3),
stacked greedily: each experiment's baseline carries the flags kept so far,
so every row of the experiment log names what it was measured on top of.

    nohup python3 tools/queue_tier1.py > data/experiments/tier1.log 2>&1 &
    python3 tools/queue_tier1.py --status

Waits for --wait-for (default: the I4 arena queue's DONE, since both use every
core), then runs tools/ab_train.py once per experiment below on the frozen
rollout benchmark (data/bench/d_roll_v1). After each, the arm with the best
mean paired difference among those decided "keep" joins the stack; if none
is kept the stack is unchanged. State (the stack and finished experiments) is
in data/experiments/tier1/state.json; rerun the same command to resume.
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PY = os.environ.get("WINGSPAN_PYTHON", str(ROOT.parent / "rs" / "train" / ".venv" / "bin" / "python"))
BENCH = ROOT / "data" / "bench" / "d_roll_v1"
OUT = ROOT / "data" / "experiments" / "tier1"
STOP = {"n": 0}

# Shared by every arm: today's training settings (TRAINING.md / the all4 run),
# a window holding the whole 20k-game set, a 500-game early-stopping split.
COMMON = "--card-drop 0.5 --value-weight 0.5 --batch 512 --lr 3e-4 --wd 0.01 --width 256 --blocks 4 " \
         "--window-games 20000 --window 100000000 --log-every 100"

# (name, hypothesis, threshold, [arms]). The baseline arm is added in front.
EXPERIMENTS = [
    ("F1-dropout", "Rescaling card-dropout survivors removes the train/inference mismatch and lowers test value CE",
     "value_ce:-0.01", ["rescale:--drop-mode rescale", "random:--drop-mode random"]),
    ("V1c-early-stop", "Early stopping without the 25% floor, or per head, keeps a less-memorized value head",
     "value_ce:-0.01", ["nofloor:--early-floor 0", "perhead:--early-floor 0 --early-metric per-head"]),
    ("V1a-value-per-game", "Weighting the value loss per game (or K positions per game) reduces outcome memorization",
     "value_ce:-0.01", ["pergame:--value-per-game 1", "k16:--value-positions 16"]),
    ("I3-small-net", "A smaller net (width 128, 3 blocks) memorizes less and is no worse on test value CE",
     "value_ce:-0.005", ["w128b3:--width 128 --blocks 3"]),
]


def load_state() -> dict:
    try:
        return json.loads((OUT / "state.json").read_text())
    except (OSError, ValueError):
        return {"stack": [], "done": {}}


def save_state(st: dict) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    tmp = OUT / "state.json.tmp"
    tmp.write_text(json.dumps(st, indent=1))
    os.replace(tmp, OUT / "state.json")


def main() -> int:
    global OUT
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wait-for", default=str(ROOT / "data" / "experiments" / "i4" / "DONE"))
    ap.add_argument("--seeds", nargs="+", type=int, default=[1, 2, 3])
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--status", action="store_true")
    ap.add_argument("--bench", default=str(BENCH), help="benchmark dir with train/ and test/ (tests: a tiny one)")
    ap.add_argument("--out", default=None)
    ap.add_argument("--val-games", default="500")
    a = ap.parse_args()
    if a.out:
        OUT = Path(a.out)
    bench = Path(a.bench)
    st = load_state()
    if a.status:
        print(json.dumps(st, indent=1))
        return 0
    signal.signal(signal.SIGINT, lambda *_: STOP.__setitem__("n", 1))
    while not Path(a.wait_for).exists() or not (bench / "DONE").exists():
        if STOP["n"]:
            return 130
        time.sleep(60)
    for name, hyp, thr, arms in EXPERIMENTS:
        if name in st["done"]:
            continue
        stack = " ".join(st["stack"])
        base_args = stack
        arm_list = [f"base:{base_args}"] + [f"{lab}:{(stack + ' ' + args).strip()}" for lab, args in (x.split(':', 1) for x in arms)]
        cmd = [PY, str(ROOT / "tools" / "ab_train.py"), "--name", name, "--data", str(bench / "train"),
               "--val-games", a.val_games, "--test-dir", str(bench / "test"), "--arms", *arm_list,
               "--seeds", *map(str, a.seeds), "--steps", str(a.steps), "--threads", str(a.threads),
               "--common", COMMON, "--threshold", thr, "--hypothesis", f"{hyp} (on top of: {stack or 'nothing'})",
               "--out", str(OUT / name), "--panel"]
        print(f"{time.strftime('%F %T')} {name}: {shlex.join(cmd)}", flush=True)
        p = subprocess.Popen(cmd, start_new_session=True)
        while p.poll() is None:
            if STOP["n"]:
                p.send_signal(signal.SIGINT)
                p.wait()
                print("stopped; rerun to resume", flush=True)
                return 130
            time.sleep(5)
        try:
            summ = json.loads((OUT / name / "summary.json").read_text())
        except (OSError, ValueError):
            print(f"{name}: no summary (exit {p.returncode}); rerun to resume", flush=True)
            return 1
        arms_s = summ.get("arms", {})
        if any(r.get("decision") == "incomplete" for r in arms_s.values()):
            print(f"{name}: incomplete; rerun to resume", flush=True)
            return 1
        metric = thr.split(":")[0]
        kept = [(lab, r) for lab, r in arms_s.items() if r.get("decision") == "keep"]
        best = None
        if kept:
            best = min(kept, key=lambda kv: kv[1]["diff"][metric]["mean"] * (1 if float(thr.split(":")[1]) < 0 else -1))
            args = dict(x.split(":", 1) for x in arms)[best[0]]
            st["stack"].append(args)
        st["done"][name] = {"kept": best[0] if best else None, "decisions": {k: v.get("decision") for k, v in arms_s.items()}}
        save_state(st)
        print(f"{time.strftime('%F %T')} {name}: kept {best[0] if best else 'nothing'}; stack now: {' '.join(st['stack']) or '(empty)'}",
              flush=True)
    (OUT / "DONE").write_text(" ".join(st["stack"]) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
