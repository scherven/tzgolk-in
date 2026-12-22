#!/usr/bin/env python3
"""Bring this computer's code up to date with another's, and rebuild, as a
trainctl job. The other computer can start it when nobody is here:

    python selfplay/tools/pc_update.py setup --peer mac     # once, on the PC
    trainctl.py start pc-update --machine pc                # any time, from the Mac

It runs `trainctl.py sync-code PEER` (fast-forward only: it stops, and changes
nothing, if this computer has commits or edits of its own in the way) and then
builds the game programs. It refuses while a training run is going here,
because a build takes the processors. status.json: iter 1 and 2 are the two
steps, `note` says how it ended, and `rc` is 0 only if both worked. The output
is in RUN/ppo.out.
"""
import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).parent))
import trainctl  # noqa: E402

BUILD = ["cargo", "build", "--release", "-p", "mtg-room", "-p", "mtg-ai"]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["setup", "run"])
    ap.add_argument("--peer", default="mac")
    ap.add_argument("--job", type=Path)
    ap.add_argument("--no-sync", action="store_true", help="only build (test)")
    ap.add_argument("--no-build", action="store_true", help="only fetch (test)")
    a = ap.parse_args()
    root = Path(trainctl.load_cfg()["runs"]).expanduser()
    if a.what == "setup":
        rd = root / "pc-update"
        rd.mkdir(parents=True, exist_ok=True)
        cmd = ["{py}", "selfplay/tools/pc_update.py", "run", "--peer", a.peer, "--job", "{run}"]
        trainctl.atomic_write(rd / "config.json", json.dumps({"kind": "job", "cmd": cmd}, indent=1))
        trainctl.atomic_write(rd / "OWNER", trainctl.load_cfg()["name"])
        print(f"{rd} is ready")
        return

    rd = a.job
    (rd / "ppo.pid").write_text(str(os.getpid()))

    def status(it, note, **kw):
        trainctl.atomic_write(rd / "status.json", json.dumps(
            {"run": rd.name, "iter": it, "iters": 2, "updated": time.strftime("%Y-%m-%d %H:%M:%S"), "note": note, **kw}))
        print(time.strftime("%H:%M:%S"), note, flush=True)

    busy = [d.name for d in root.iterdir() if d.is_dir() and d != rd and (d / "config.json").exists() and trainctl.running(d)]
    if busy:
        status(0, f"not started: {', '.join(sorted(busy))} running here", rc=2)
        sys.exit(2)
    for it, note, cmd, cwd, skip in (
            (0, "fetching code", [sys.executable, str(REPO / "selfplay/tools/trainctl.py"), "sync-code", a.peer], REPO, a.no_sync),
            (1, "building", BUILD, REPO / "mtg", a.no_build)):
        if skip:
            continue
        status(it, note)
        try:
            rc = subprocess.run(cmd, cwd=cwd).returncode
        except OSError as e:
            print(e, flush=True)
            rc = 127
        if rc:
            status(it, f"failed while {note} (code {rc})", rc=rc)
            sys.exit(rc)
        if it == 0:
            # sync-code also ends well when it left a branch alone: compare.
            node = trainctl.Node(trainctl.load_cfg())
            theirs = trainctl.call(node.peer_url(a.peer), "status", {}, node.cfg["token"])["code"]
            behind = [k for k, v in trainctl.code_versions().items() if v.get("head") != theirs.get(k, {}).get("head")]
            if behind:
                status(0, f"not updated: {', '.join(behind)} has commits or edits of its own here; nothing built", rc=3)
                sys.exit(3)
    head = subprocess.run(["git", "rev-parse", "--short=8", "HEAD"], cwd=REPO, capture_output=True, text=True).stdout.strip()
    status(2, f"up to date at {head} and built", rc=0)


if __name__ == "__main__":
    main()
