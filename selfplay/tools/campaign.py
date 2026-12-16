#!/usr/bin/env python3
"""Run one or more PPO runs side by side until a deadline, for any game.

    campaign.py CAMPAIGN.json

A campaign file (paths are relative to the repo root, the parent of selfplay/):

    {
      "name": "brass-pilot",
      "bin": "brass/ai/target/release/brass-sp",
      "runs_dir": "brass/data.nosync/runs",
      "hours": 8,
      "common": ["--players", "2", "--games", "1000", "--eval-every", "25",
                 "--eval-deals", "200", "--threads", "6"],
      "runs": {"pilot-a": [], "pilot-b": ["--residual"]}
    }

- Each run gets `ppo.py --bin BIN --run RUNS_DIR/NAME --iters 1000000
  --stop-at DEADLINE` plus `common` plus its own args. All runs stop at the
  same deadline, `hours` after the first launch. The deadline is saved in
  RUNS_DIR/NAME.stop_at, so a restart keeps it. Drop "hours" to run until
  `--iters` (give it in "common").
- Each run resumes after a crash on its own (5 tries). Under launchd the
  campaign itself is also restarted on a crash.
- SIGTERM / Ctrl-C: every run finishes its iteration, saves and exits.

The Python with torch is taken from $SELFPLAY_PYTHON, selfplay/train/.venv or
rs/train/.venv, in that order.

Under launchd (start with python3.12: macOS blocks launchd-started bash from
~/Documents):

    python3 selfplay/tools/service.py start NAME --log RUNS_DIR/NAME.log -- \\
        /usr/local/bin/python3.12 selfplay/tools/campaign.py CAMPAIGN.json
"""

from __future__ import annotations

import json
import os
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STOPPING = threading.Event()
PROCS: dict[str, subprocess.Popen] = {}


def log(msg: str):
    print(f"{time.strftime('%F %T')}  campaign: {msg}", flush=True)


def find_python() -> str:
    for c in (os.environ.get("SELFPLAY_PYTHON"), ROOT / "selfplay" / "train" / ".venv" / "bin" / "python",
              ROOT / "rs" / "train" / ".venv" / "bin" / "python"):
        if c and Path(c).exists():
            return str(c)
    sys.exit("no Python with torch: set SELFPLAY_PYTHON or create selfplay/train/.venv (requirements.txt)")


def on_signal(sig, frame):
    STOPPING.set()
    for p in list(PROCS.values()):
        try:
            p.send_signal(signal.SIGTERM)
        except ProcessLookupError:
            pass


def run(cmd: list[str], name: str, stop_at: float | None) -> int:
    for attempt in range(5):
        p = subprocess.Popen(cmd, cwd=ROOT)
        PROCS[name] = p
        rc = p.wait()
        if rc == 0 or STOPPING.is_set() or (stop_at and time.time() >= stop_at):
            log(f"{name} exited {rc}")
            return rc
        log(f"{name} crashed ({rc}); retrying in 30 s (attempt {attempt + 2}/5)")
        time.sleep(30)
    return 1


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    c = json.loads(Path(sys.argv[1]).read_text())
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    runs_dir = ROOT / c["runs_dir"]
    runs_dir.mkdir(parents=True, exist_ok=True)
    stop_at = None
    if c.get("hours"):
        sf = runs_dir / f"{c['name']}.stop_at"
        if not sf.exists():
            sf.write_text(str(time.time() + float(c["hours"]) * 3600))
        stop_at = float(sf.read_text())
        log(f"{c['name']}: runs until {time.strftime('%F %T', time.localtime(stop_at))}")
    py = find_python()
    rcs: dict[str, int] = {}
    threads = []
    for name, extra in c["runs"].items():
        cmd = [py, str(ROOT / "selfplay" / "train" / "ppo.py"), "--bin", str(ROOT / c["bin"]), "--run", str(runs_dir / name)]
        if stop_at:
            cmd += ["--iters", "1000000", "--stop-at", str(stop_at)]
        cmd += [*c.get("common", []), *extra]
        t = threading.Thread(target=lambda n=name, cm=cmd: rcs.__setitem__(n, run(cm, n, stop_at)))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()
    sys.exit(0 if all(r == 0 for r in rcs.values()) or STOPPING.is_set() else 1)


if __name__ == "__main__":
    main()
