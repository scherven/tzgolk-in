#!/usr/bin/env python3
"""Bring this computer's code up to date with another's, and rebuild, as a
trainctl job. The other computer can start it when nobody is here:

    python selfplay/tools/pc_update.py setup --peer mac     # once, on the PC
    trainctl.py start pc-update --machine pc                # any time, from the Mac

It runs `trainctl.py sync-code PEER` for this repository, phase and Antikythera
(fast-forward only: a checkout with commits or edits of its own is left alone;
a computer without Antikythera gets it) and then builds the programs of both
engines. If one checkout could not be brought up to date it builds nothing: the
programs already here, and those runs have pinned, still work. After the build it
asks each program what it was built from: "built" means built from this code. It
refuses while a training run is going here, because a build takes the processors.
status.json: iter 1 and 2 are the two steps, `note` says how it ended, and `rc`
is 0 only if both worked. The output is in RUN/ppo.out.

When the update brings a new version of this program or of trainctl.py, the new
one takes over.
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

TOOLS = [Path(__file__), Path(trainctl.__file__)]
STARTED_WITH = [p.read_bytes() for p in TOOLS]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["setup", "run"])
    ap.add_argument("--peer", default="mac")
    ap.add_argument("--job", type=Path)
    ap.add_argument("--no-sync", action="store_true", help="only build (test)")
    ap.add_argument("--no-build", action="store_true", help="only fetch (test)")
    a = ap.parse_args()
    for f in (sys.stdout, sys.stderr):
        f.reconfigure(encoding="utf-8", errors="replace")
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
    lacks = []
    if not a.no_sync:
        status(0, "fetching code")
        r = subprocess.run([sys.executable, str(REPO / "selfplay/tools/trainctl.py"), "sync-code", a.peer], cwd=REPO, capture_output=True, encoding="utf-8", errors="replace")
        print(r.stdout + r.stderr, flush=True)
        if [p.read_bytes() for p in TOOLS] != STARTED_WITH:
            status(0, "the update brought a new version of this program: starting that one")
            sys.exit(subprocess.run([sys.executable, *sys.argv]).returncode)  # it writes its own pid and status
        if r.returncode:
            why = [l for l in r.stdout.splitlines() if "NOT " in l] or [(r.stderr.strip().splitlines() or [f"code {r.returncode}"])[-1]]
            status(0, "not updated, nothing built. " + " | ".join(why), rc=3)
            sys.exit(3)
        lacks = [l for l in r.stdout.splitlines() if "NOT IN IT" in l]
    if not a.no_build:
        status(1, "building")
        try:
            rc = subprocess.run(trainctl.build_command(), cwd=REPO / "mtg").returncode
            why = f"code {rc}"
        except (OSError, RuntimeError) as e:
            rc, why = 127, str(e)
        if rc:
            status(1, f"failed while building ({why})", rc=rc)
            sys.exit(rc)
        release = REPO / "mtg/target.nosync/release"
        bad = [f"{n}: {w}" for n in trainctl.ENGINES if (w := trainctl.behind(p) if (p := release / (n + trainctl.EXE)).exists() else "not there")]
        if bad:
            status(1, f"the build ended without an error, but its programs aren't from this code. {' | '.join(bad)}", rc=4)
            sys.exit(4)
    code = {k: v["head"][:8] for k, v in trainctl.code_versions().items()}
    done = "not built, as asked" if a.no_build else "built"
    status(2, f"up to date at {code.pop('main', '?')} and {done}" + (f" ({', '.join(f'{k} {h}' for k, h in code.items())})" if code else "") + "".join(f". {l}" for l in lacks), rc=0)


if __name__ == "__main__":
    main()
