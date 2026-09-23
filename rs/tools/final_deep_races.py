#!/usr/bin/env python3
"""final_deep_races.py -- the two 8,192-sim races on a finished net.

The main climb skips `champ` and `greedy` (they cost ~4x a fast race). This runs
them once on a converged net to get its shippable headline numbers -- vs the
pre-network champion and vs heuristic:full -- writing to the same race files the
ladder uses, so `ladder.py --report` and summarise pick them up.

    tools/final_deep_races.py                 # genm0004, 40 blocks each
    tools/final_deep_races.py --net genm0003 --blocks 40

Each race is `--resume`: blocks land on disk as they finish, so an interrupted
run continues rather than restarting. Exits 0 only when both are complete.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ladder  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--net", default="genm0004", help="checkpoint id [genm0004]")
    ap.add_argument("--blocks", type=int, default=40, help="blocks per race [40]")
    ap.add_argument("--concurrency", type=int, default=32)
    args = ap.parse_args()

    if not ladder.is_real_safetensors(ladder.CKPT / f"{args.net}.safetensors"):
        sys.exit(f"{args.net} is not a usable net in {ladder.CKPT}")

    arena = ladder.pin_arena()
    cand = ladder.net_spec(args.net, ladder.DEEP_SIMS)
    races = [
        ("champ",  ladder.OLD_CHAMPION, f"{args.net} vs the pre-network champion"),
        ("greedy", ladder.GREEDY,       f"{args.net} vs {ladder.GREEDY}"),
    ]

    for tag, baseline, label in races:
        path = ladder.RACES / f"{args.net}-{tag}.jsonl"
        have = len(ladder.blocks_in(path))
        if have >= args.blocks:
            print(f"=== {tag}: {have} blocks already on file, skipping", flush=True)
            continue
        print(f"\n=== race {tag} -- {label} ({args.blocks} blocks, from {have})",
              flush=True)
        rc = subprocess.run(
            [str(arena), "--candidate", cand, "--baseline", baseline,
             "--games", str(args.blocks * 4), "--concurrency", str(args.concurrency),
             "--out", str(path), "--resume"],
            cwd=ladder.REPO).returncode
        if rc != 0:
            print(f"  race {tag} exited {rc}", flush=True)
            return rc      # launchd (SuccessfulExit=false) restarts -> --resume continues

    print("\n=== final numbers for", args.net, flush=True)
    for tag, label in [("prev", "vs predecessor"), ("anchor", "vs p2000"),
                       ("champ", "vs old champion"), ("greedy", "vs heuristic:full")]:
        s = ladder.summarise(ladder.RACES / f"{args.net}-{tag}.jsonl")
        if s.n:
            print(f"  {label:22s} {s.mean:+6.2f} ± {s.ci:.2f} ({s.n} blocks)", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
