#!/usr/bin/env python3
"""A training run as one step of a queue (mtg/tools/lab_queue.py): start it, wait until its last iteration.

usage: python3.12 mtg/tools/run_step.py RUN [--threads N] [--swap-gb 7]

The trainer starts with the program pinned in RUN/bin and the environment in RUN/env.json. `trainctl.py start`
would replace that program by the newest build on this computer, which may hold another engine version.
Before it starts, the step waits until no rules engine is being compiled and at most --swap-gb of swap is in use.

- The run shows and pauses on the dashboard like any other. While it is paused there (RUN/STOP) this step waits,
  and the queue behind it with it.
- If the trainer dies, it is started again, at most three times in a row without a new iteration.
- Stopping the step (Ctrl-C, SIGTERM, or STOP in the queue's folder) stops the trainer. It resumes at its last iteration.
"""
import argparse
import json
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
child = None


def say(text):
    print(time.strftime("%F %T"), text, flush=True)


def stop(*_):
    if child and child.poll() is None:
        child.terminate()
        try:
            child.wait(15)
        except subprocess.TimeoutExpired:
            child.kill()
    sys.exit(130)


def alive(run):
    """Is a trainer of this run going, started by whomever?"""
    try:
        pid = int((run / "ppo.pid").read_text())
        os.kill(pid, 0)
    except (OSError, ValueError):
        return False
    r = subprocess.run(["ps", "-p", str(pid), "-o", "command="], capture_output=True, text=True).stdout
    return str(run) in r


def iteration(run):
    try:
        return json.loads((run / "status.json").read_text())["iter"]
    except (OSError, ValueError, KeyError):
        return 0


def busy(limit_gb):
    """Why the computer has no room for a run now, or None."""
    if sys.platform != "darwin":
        return None
    m = re.search(r"used = ([\d.]+)M", subprocess.run(["sysctl", "-n", "vm.swapusage"], capture_output=True, text=True).stdout)
    if m and float(m[1]) > 1024 * limit_gb:
        return f"{float(m[1]) / 1024:.1f} GB of swap in use"
    if "--crate-name engine" in subprocess.run(["ps", "-axo", "command="], capture_output=True, text=True).stdout:
        return "a rules engine is being compiled"
    return None


def main():
    global child
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("run", type=Path)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--swap-gb", type=float, default=7)
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    run = a.run.resolve()
    cfg = json.loads((run / "config.json").read_text())
    program = run / "bin" / Path(cfg["bin"]).name
    if not program.exists():
        sys.exit(f"{program} is missing")
    env = {**os.environ, **{k: v.replace("{repo}", str(REPO)) for k, v in json.loads((run / "env.json").read_text()).items()}}
    cmd = [sys.executable, str(REPO / "selfplay/train/ppo.py"), "--run", str(run), "--bin", str(program), "--threads", str(a.threads), "--device", cfg["device"]]
    tries, before, waiting = 0, -1, None
    (run / "STOP").unlink(missing_ok=True)  # this step is the order to start
    while True:
        last = json.loads((run / "config.json").read_text())["iters"]
        now = iteration(run)
        if now >= last and not alive(run):
            return say(f"{run.name}: {now} of {last} iterations done")
        if alive(run) or (run / "STOP").exists():
            time.sleep(3)
            continue
        why = busy(a.swap_gb)
        if why:
            if why.split()[-1] != waiting:
                waiting = why.split()[-1]
                say(f"waiting: {why}")
            time.sleep(10)
            continue
        waiting = None
        tries = 1 if now > before else tries + 1
        before = now
        if tries > 3:
            sys.exit(f"{run.name}: the trainer ended three times at iteration {now}; see {run / 'ppo.out'}")
        say(f"{run.name}: start at iteration {now} of {last}, {a.threads} threads")
        with open(run / "ppo.out", "ab") as out:
            child = subprocess.Popen(cmd, cwd=REPO, env=env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
            while child.poll() is None:  # not wait(): the signal handler couldn't wait for the child then
                time.sleep(0.5)
        say(f"{run.name}: the trainer ended with code {child.returncode} at iteration {iteration(run)}")
        time.sleep(2)


if __name__ == "__main__":
    main()
