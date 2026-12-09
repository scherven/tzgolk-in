#!/usr/bin/env python3
"""Stage-1 pilot: two 2-player PPO runs side by side (6 threads each), the
same in every way except the critic:
    pilot-a = plain critic
    pilot-b = residual critic over "VP if the era ended now"
Both stop at one wall-clock deadline, HOURS (default 8) after the first
launch. The deadline is saved in runs/pilot.stop_at, so a restart keeps it.
Each run resumes after a crash (up to 5 tries; launchd covers the rest).

Launch under launchd. It must be started by python3.12: macOS blocks
launchd-started bash from ~/Documents.

    python3 selfplay/tools/service.py start brass-pilot --log brass/data.nosync/runs/pilot.log -- \\
        /usr/local/bin/python3.12 brass/ai/pilot.py
    python3 selfplay/tools/watch.py brass/data.nosync/runs/pilot-a      (or pilot-b)
    python3 selfplay/tools/service.py stop brass-pilot                 (finishes the iteration, saves)
"""

from __future__ import annotations

import os
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUNS = ROOT / "brass" / "data.nosync" / "runs"
PY = str(ROOT / "rs" / "train" / ".venv" / "bin" / "python")
BIN = str(ROOT / "brass" / "ai" / "target" / "release" / "brass-sp")
HOURS = float(os.environ.get("HOURS", "8"))

STOPPING = threading.Event()
PROCS: dict[str, subprocess.Popen] = {}


def log(msg: str):
    print(f"{time.strftime('%F %T')}  pilot: {msg}", flush=True)


def on_signal(sig, frame):
    STOPPING.set()
    for p in list(PROCS.values()):
        try:
            p.send_signal(signal.SIGTERM)
        except ProcessLookupError:
            pass


def run(name: str, extra: list[str], stop_at: float) -> int:
    cmd = [PY, str(ROOT / "selfplay" / "train" / "ppo.py"), "--bin", BIN, "--run", str(RUNS / name),
           "--players", "2", "--games", "1000", "--iters", "1000000", "--stop-at", str(stop_at),
           "--eval-every", "25", "--eval-deals", "200", "--threads", "6", *extra]
    for attempt in range(5):
        p = subprocess.Popen(cmd, cwd=ROOT)
        PROCS[name] = p
        rc = p.wait()
        if rc == 0 or STOPPING.is_set() or time.time() >= stop_at:
            log(f"{name} exited {rc}")
            return rc
        log(f"{name} crashed ({rc}); retrying in 30 s (attempt {attempt + 2}/5)")
        time.sleep(30)
    return 1


def main():
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    RUNS.mkdir(parents=True, exist_ok=True)
    sf = RUNS / "pilot.stop_at"
    if not sf.exists():
        sf.write_text(str(time.time() + HOURS * 3600))
    stop_at = float(sf.read_text())
    log(f"runs until {time.strftime('%F %T', time.localtime(stop_at))}")
    rcs = {}
    ts = [threading.Thread(target=lambda n=n, e=e: rcs.__setitem__(n, run(n, e, stop_at)))
          for n, e in (("pilot-a", []), ("pilot-b", ["--residual"]))]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    sys.exit(0 if all(r == 0 for r in rcs.values()) or STOPPING.is_set() else 1)


if __name__ == "__main__":
    main()
