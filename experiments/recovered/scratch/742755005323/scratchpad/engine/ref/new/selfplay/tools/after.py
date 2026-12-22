#!/usr/bin/env python3
"""Start campaigns as launchd services once another service has stopped.

    python3 selfplay/tools/service.py start NAME-wait --log LOG -- \\
        /usr/local/bin/python3.12 selfplay/tools/after.py WAIT_FOR CAMPAIGN.json [CAMPAIGN.json ...]

Polls `service.py status WAIT_FOR` until it is no longer running, then starts
each campaign as the service named by its "name", logging to
RUNS_DIR/NAME.log. A campaign whose service is already running is skipped, so
a restart is harmless. SIGTERM / Ctrl-C while waiting exits cleanly.
"""

from __future__ import annotations

import json
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PY = "/usr/local/bin/python3.12"
stopping = False


def on_signal(sig, frame):
    global stopping
    stopping = True


def running(name: str) -> bool:
    r = subprocess.run([PY, "selfplay/tools/service.py", "status", name], cwd=ROOT, capture_output=True, text=True)
    return ": running" in r.stdout


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    wait_for, camps = sys.argv[1], sys.argv[2:]
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    while running(wait_for):
        if stopping:
            print("stopped while waiting", flush=True)
            return
        time.sleep(60)
    print(f"{time.strftime('%F %T')} {wait_for} is done", flush=True)
    bad = 0
    for c in camps:
        camp = json.loads((ROOT / c).read_text())
        name = camp["name"]
        if running(name):
            print(f"{name} already running", flush=True)
            continue
        log = ROOT / camp["runs_dir"] / f"{name}.log"
        r = subprocess.run([PY, "selfplay/tools/service.py", "start", name, "--log", str(log), "--",
                            PY, "selfplay/tools/campaign.py", c], cwd=ROOT, capture_output=True, text=True)
        print(f"{time.strftime('%F %T')} {name}: {(r.stdout + r.stderr).strip()}", flush=True)
        bad |= r.returncode != 0
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
