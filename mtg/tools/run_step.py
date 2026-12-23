#!/usr/bin/env python3
"""A training run as one step of a queue (mtg/tools/lab_queue.py): start it, wait until its last iteration.

usage: python3.12 mtg/tools/run_step.py RUN [--threads N] [--flat-evals K --flat-gain G --flat-after ITER]
                                              [PPO ARGS, for a run that does not exist yet]

The trainer starts with the program pinned in RUN/bin and the environment in RUN/env.json.

- A run that isn't there yet is made with the PPO ARGS given here (as in `trainctl.py new`), --bin among them, and with
  this step's MTG_* and SELFPLAY_* variables. Once it exists they are ignored, so the same step also resumes it. Only the
  program is compared: a step for aky-play (Antikythera) refuses a run of the same name that mtg-play (phase) began.
  The run goes on with its own copy of it, whatever --bin points to; RUN/config.json says what that was built from.
- The run shows and pauses on the dashboard like any other. While it is paused there (RUN/STOP) this step waits,
  and the queue behind it with it.
- If the trainer dies, it is started again, at most three times in a row without a new iteration.
- Stopping the step (Ctrl-C, SIGTERM, or STOP in the queue's folder) stops the trainer. It resumes at its last iteration.
- With --flat-evals K the run also ends when it has stopped improving: the mean win rate of its last K evals against
  its fixed opponent (RUN/eval, not the ones against its own past) is less than G above the mean of the K before.
  Checked from iteration ITER on. It writes RUN/FLAT.json and the queue goes on; delete that file to train further.
  One eval of 400 deals is only good to about 2.4 points, so K should be 3 or more.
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
sys.path.insert(0, str(REPO / "selfplay/tools"))
import trainctl  # noqa: E402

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
        if os.name != "nt":  # there, signal 0 is Ctrl-C
            os.kill(pid, 0)
    except (OSError, ValueError):
        return False
    if os.name == "nt":
        r = subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"],
                           capture_output=True, text=True).stdout
        return run.name in r and "ppo.py" in r
    r = subprocess.run(["ps", "-p", str(pid), "-o", "command="], capture_output=True, text=True).stdout
    return str(run) in r


def iteration(run):
    try:
        return json.loads((run / "status.json").read_text())["iter"]
    except (OSError, ValueError, KeyError):
        return 0


def flat(run, k, gain, after):
    """The evidence that the run has stopped improving, or None."""
    rows = []
    for p in (run / "eval").glob("i*-vs-*.json"):
        m = re.fullmatch(r"i(\d+)-vs-(.+)", p.stem)
        if not m or re.fullmatch(r"i\d+", m[2]):
            continue
        try:
            rows.append((int(m[1]), m[2], json.loads(p.read_text())["win"]))
        except (OSError, ValueError, KeyError):
            continue  # being written
    if not rows:
        return None
    rows.sort()
    vs = rows[-1][1]
    rows = [r for r in rows if r[1] == vs and r[0] > 0]
    if len(rows) < 2 * k or rows[-1][0] < after:
        return None
    new, old = (sum(r[2] for r in part) / k for part in (rows[-k:], rows[-2 * k:-k]))
    if new - old >= gain:
        return None
    return {"iter": rows[-1][0], "vs": vs, "last": round(new, 4), "before": round(old, 4), "evals": k, "gain_needed": gain}


def create(run, args, threads):
    """Start a new run and stop it once it has saved its settings and program; the main loop then resumes it."""
    if not trainctl.given(args, "--bin"):
        sys.exit(f"{run} doesn't exist, and no PPO ARGS with --bin were given to make it")
    env = trainctl.run_env()
    run.mkdir(parents=True, exist_ok=True)
    trainctl.atomic_write(run / "env.json", json.dumps(env, indent=1))
    trainctl.atomic_write(run / "OWNER", trainctl.load_cfg()["name"])
    cmd = [sys.executable, str(REPO / "selfplay/train/ppo.py"), "--run", str(run), *args, "--threads", str(threads)]
    if not trainctl.given(args, "--device"):
        cmd += ["--device", trainctl.device()]
    say(f"{run.name}: new run")
    global child
    with open(run / "ppo.out", "ab") as out:
        child = subprocess.Popen(cmd, cwd=REPO, env=dict(os.environ), stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        while child.poll() is None and iteration(run) < 1:
            time.sleep(0.5)
        if child.poll() is None:
            (run / "STOP").write_text("after")
            while child.poll() is None:
                time.sleep(0.5)
    if not (run / "config.json").exists():
        sys.exit(f"{run.name}: the trainer ended before it saved its settings; see {run / 'ppo.out'}")


def main():
    global child
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter, allow_abbrev=False)
    ap.add_argument("run", type=Path)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--flat-evals", type=int, default=0, help="0: no such rule")
    ap.add_argument("--flat-gain", type=float, default=0.01)
    ap.add_argument("--flat-after", type=int, default=0, help="iteration")
    a, ppo_args = ap.parse_known_args()
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    run = a.run.resolve()
    if not (run / "config.json").exists():
        create(run, [x for x in ppo_args if x != "--"], a.threads)
    cfg = json.loads((run / "config.json").read_text())
    name = trainctl.program(cfg)
    asked = trainctl.given(ppo_args, "--bin")
    wanted = trainctl.program({"bin": asked}) if asked else name
    if wanted != name:
        sys.exit(f"{run.name} exists and was made with {name}, this step is for {wanted}: give the new run another name")
    program = run / "bin" / (name + trainctl.EXE)
    if not program.exists():
        sys.exit(f"{program} is missing")
    env = {**os.environ, **{k: v.replace("{repo}", str(REPO)) for k, v in json.loads((run / "env.json").read_text()).items()}}
    cmd = [sys.executable, str(REPO / "selfplay/train/ppo.py"), "--run", str(run), "--bin", str(program), "--threads", str(a.threads), "--device", cfg["device"]]
    tries, before, looked = 0, -1, 0.0
    (run / "STOP").unlink(missing_ok=True)  # this step is the order to start
    while True:
        last = json.loads((run / "config.json").read_text())["iters"]
        now = iteration(run)
        if (run / "FLAT.json").exists() and not alive(run):
            return say(f"{run.name}: ended at iteration {now}, no longer improving: {(run / 'FLAT.json').read_text()}")
        if now >= last and not alive(run):
            return say(f"{run.name}: {now} of {last} iterations done")
        if alive(run) or (run / "STOP").exists():
            time.sleep(3)
            continue
        tries = 1 if now > before else tries + 1
        before = now
        if tries > 3:
            sys.exit(f"{run.name}: the trainer ended three times at iteration {now}; see {run / 'ppo.out'}")
        say(f"{run.name}: start at iteration {now} of {last}, {a.threads} threads")
        with open(run / "ppo.out", "ab") as out:
            child = subprocess.Popen(cmd, cwd=REPO, env=env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
            while child.poll() is None:  # not wait(): the signal handler couldn't wait for the child then
                time.sleep(0.5)
                if a.flat_evals and time.time() - looked > 20 and not (run / "STOP").exists():
                    looked = time.time()
                    why = flat(run, a.flat_evals, a.flat_gain, a.flat_after)
                    if why:
                        say(f"{run.name}: no longer improving, stopping: {why}")
                        (run / "FLAT.json").write_text(json.dumps(why))
                        (run / "STOP").write_text("after")
        if (run / "FLAT.json").exists():
            (run / "STOP").unlink(missing_ok=True)
        say(f"{run.name}: the trainer ended with code {child.returncode} at iteration {iteration(run)}")
        time.sleep(2)


if __name__ == "__main__":
    main()
