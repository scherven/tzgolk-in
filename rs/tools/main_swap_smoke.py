#!/usr/bin/env python3
"""main_swap_smoke.py -- prove the SMALL->MAIN size swap works, cheaply.

Before committing a machine to a multi-day `main` campaign, this runs the whole
`main` pipeline once at toy scale and checks it end to end:

    train (main, from scratch)  ->  export  ->  it is a real safetensors
                                             ->  its width is 512 (i.e. MAIN)
                                             ->  arena can load and play it

It trains for a handful of steps on an existing replay directory, so the net is
deliberately weak -- correctness of the *plumbing* is the point, not strength.
Nothing it writes lands in data/net/ckpt or the ladder ledger: everything goes
under a scratch directory (default data/loop/smoke, removed on each run), so it
is safe to run while the live ladder is training.

    tools/main_swap_smoke.py                 # ~1-2 min; train + export + race
    tools/main_swap_smoke.py --no-race       # skip the arena load check
    tools/main_swap_smoke.py --steps 60      # train a little longer
    tools/main_swap_smoke.py --keep          # leave the scratch dir for inspection

Exit code 0 iff every check passed.
"""

from __future__ import annotations

import argparse
import json
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ladder  # find_python, is_real_safetensors, games_in, REPO, CKPT  # noqa: E402

REPO = ladder.REPO
SMOKE_GEN = 9999   # a generation number the ladder will never mint


def newest_replay() -> Path | None:
    """The newest replay-gen* directory that actually has games."""
    best = None
    for p in sorted((REPO / "data").glob("replay-gen*")):
        if p.is_dir() and ladder.games_in(p) > 0:
            best = p
    return best


def width_of(path: Path) -> int | None:
    """Network width from a safetensors metadata header (torch-free)."""
    try:
        with path.open("rb") as f:
            n = struct.unpack("<Q", f.read(8))[0]
            meta = json.loads(f.read(n)).get("__metadata__", {})
        return int(meta.get("width", 0)) or None
    except (OSError, ValueError, json.JSONDecodeError, struct.error):
        return None


def run(cmd: list[str], label: str) -> bool:
    print(f"\n=== {label}\n  {' '.join(cmd)}")
    t0 = time.time()
    r = subprocess.run(cmd, cwd=REPO)
    print(f"  [{label}] exit {r.returncode} in {(time.time() - t0):.0f}s")
    return r.returncode == 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--replay", type=Path, default=None,
                    help="replay dir to train on [newest replay-gen* with games]")
    ap.add_argument("--scratch", type=Path, default=REPO / "data" / "loop" / "smoke")
    ap.add_argument("--steps", type=int, default=30, help="training steps [30]")
    ap.add_argument("--batch", type=int, default=128, help="batch size [128]")
    ap.add_argument("--no-race", action="store_true", help="skip the arena load check")
    ap.add_argument("--race-games", type=int, default=2)
    ap.add_argument("--race-sims", type=int, default=32)
    ap.add_argument("--keep", action="store_true", help="keep the scratch dir")
    args = ap.parse_args()

    replay = args.replay or newest_replay()
    if replay is None or not replay.is_dir():
        print("no usable replay-gen* directory to train on; run some self-play first")
        return 2
    print(f"replay      : {replay}  ({ladder.games_in(replay)} games)")
    print(f"scratch     : {args.scratch}  (never touches data/net/ckpt)")

    torch_py = ladder.find_python("torch", "training")
    st_py = ladder.find_python("safetensors", "exporting")

    scratch = args.scratch
    shutil.rmtree(scratch, ignore_errors=True)
    scratch.mkdir(parents=True, exist_ok=True)

    checks: list[tuple[str, bool]] = []

    # 1 -- train MAIN, from scratch (deliberately NO --init: arch.py says the
    #      swap to main is a retrain, not net surgery).
    ok = run([torch_py, "train/train.py", "--replay", str(replay),
              "--out", str(scratch), "--gen", str(SMOKE_GEN),
              "--steps", str(args.steps), "--batch", str(args.batch),
              "--size", "main", "--device", "cpu"],
             f"train main from scratch ({args.steps} steps)")
    checks.append(("train (main, from scratch) exits clean", ok))

    ckpt_base = scratch / f"gen{SMOKE_GEN:04d}"
    out_st = scratch / f"gen{SMOKE_GEN:04d}.safetensors"

    # 2 -- export to safetensors.
    if ok:
        ok = run([st_py, "train/export.py", "--ckpt", str(ckpt_base),
                  "--out", str(out_st)], "export to safetensors")
        checks.append(("export exits clean", ok))

    # 3 -- it is a real container, and it is MAIN (width 512).
    real = ladder.is_real_safetensors(out_st) if out_st.exists() else False
    checks.append(("exported file is a real safetensors container", real))
    w = width_of(out_st)
    checks.append((f"architecture is MAIN (width 512, got {w})", w == 512))

    # 4 -- arena can load and play a MAIN net (loadability, not strength).
    if real and not args.no_race:
        arena = REPO / "target" / "release" / "arena"
        spec = f"mcts:{args.race_sims}:{out_st}@0.5:deeper,pri=eval"
        raced = run([str(arena), "--candidate", spec, "--baseline", "heuristic:32",
                     "--games", str(args.race_games),
                     "--out", str(scratch / "race.jsonl")],
                    f"arena loads and plays the MAIN net ({args.race_games} games)")
        checks.append(("arena loads and plays the MAIN net", raced))

    print("\n" + "=" * 60)
    all_ok = all(v for _, v in checks)
    for name, v in checks:
        print(f"  [{'PASS' if v else 'FAIL'}]  {name}")
    print("=" * 60)
    print("  RESULT:", "PASS -- the main swap is ready to launch" if all_ok
          else "FAIL -- see above; do not launch the main campaign yet")

    if not args.keep:
        shutil.rmtree(scratch, ignore_errors=True)
    else:
        print(f"\n  scratch kept at {scratch}")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
