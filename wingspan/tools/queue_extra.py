#!/usr/bin/env python3
"""Extra Tier-2 arenas, run after queue 4 (user's request, 2026-12-02):

  T2x-mix      mix=0.75, mix=1 (queue 4 only tried less playout: both worse)
  T2x-playout  mix=0.5 with greedy3 playouts instead of random ones

Same protocol as queue_tier2.py (its Q class): paired deals, 200 blocks, seed
43, confirmation seed 1047, time calibration (an arm more than 10% off runs
-eqsims and -eqtime and is decided on -eqtime), threshold utility>0, baseline
3 x mcts:200:REF,mix=0.5. Resumable: rerun to continue; Ctrl-C loses nothing.

    nohup python3 tools/queue_extra.py >> data/experiments/tier2x.log 2>&1 &
    python3 tools/queue_extra.py --status
"""
from __future__ import annotations

import argparse
import json
import signal
import sys
import time
from pathlib import Path

import queue_tier2 as t2

ROOT = t2.ROOT


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ref", default=str(ROOT / "data" / "experiments" / "tier1" / "reference" / "ref.safetensors"))
    ap.add_argument("--wait-for", default=str(ROOT / "data" / "experiments" / "tier2" / "DONE"))
    ap.add_argument("--out", default=str(ROOT / "data" / "experiments" / "tier2x"))
    ap.add_argument("--bin-dir", default=str(ROOT / "data" / "experiments" / "tier2x" / "bin"),
                    help="arena and calib (a frozen copy of the binaries queue 4 used)")
    ap.add_argument("--sims", type=int, default=200)
    ap.add_argument("--blocks", type=int, default=200)
    ap.add_argument("--seed", type=int, default=43)
    ap.add_argument("--confirm-seed", type=int, default=1047)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--calib-decisions", type=int, default=300)
    ap.add_argument("--time-tol", type=float, default=0.10)
    ap.add_argument("--status", action="store_true")
    a = ap.parse_args()
    q = t2.Q(a)
    if a.status:
        print(json.dumps(q.st, indent=1))
        return 0
    signal.signal(signal.SIGINT, lambda *_: t2.STOP.__setitem__("n", 1))
    while not Path(a.wait_for).exists():
        if t2.STOP["n"]:
            return 130
        time.sleep(30)
    S, ref = a.sims, a.ref
    B = t2.spec(S, ref, mix=0.5)
    groups = [
        ("T2x-mix", B, [("mix0.75", S, ref, {"mix": 0.75}), ("mix1", S, ref, {"mix": 1})],
         "More playout in the leaf than mix 0.5 plays better (less was worse)"),
        ("T2x-playout", B, [("mix0.5-greedy3", S, ref, {"mix": 0.5, "greedy3": 0})],
         "Greedy3 playouts make the net search stronger (they made plain rollout search stronger per sim)"),
    ]
    for name, base, arms, hyp in groups:
        rc = q.group(name, base, arms, hyp)
        if rc:
            if rc == 130:
                t2.say("stopped; rerun to resume")
            return rc
    (q.out / "DONE").write_text("ok\n")
    t2.say("extra arenas done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
