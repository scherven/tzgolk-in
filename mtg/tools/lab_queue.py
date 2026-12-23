#!/usr/bin/env python3
"""One lane of a shared experiment queue, as a trainctl job: commands run one
at a time, so experiments started by different people or agents never compete
for the same processor and their timings stay comparable.

usage: python3.12 mtg/tools/lab_queue.py --lane cpu --job RUN_DIR [--dir DIR] [--threads N]
       python3.12 mtg/tools/lab_queue.py --lane cpu --add NAME [--prio 50]
              [--env K=V ...] [--timeout SECS] -- CMD ...
       python3.12 mtg/tools/lab_queue.py --lane cpu --list

DIR (default mtg/data.nosync/lab/queue)/LANE holds one JSON file per step,
PRIO-NAME.json: {"name", "cmd", "env", "timeout"}. The runner takes the first
by file name that has no result yet (lower prio first), so a more urgent step
can be put in front of waiting ones. In cmd and env values "{threads}" is the
lane's thread count, "{repo}" the repository, "{py}" this Python, "{run}" the
job's folder and "{bin:NAME}" this computer's newest build of a program, copied
to RUN_DIR/bin at first use so that a rebuild can't change a job halfway. For the
programs that say what they were built from (mtg-play, aky-play and the like) the
step's log names it, and says so when that isn't what lies in the checkouts.

A queue that is to move to another computer lives in its job's folder
(--dir {run}/queue) and names only files under {run} or {repo}.

Results, next to the step: PRIO-NAME.log (stdout and stderr) and
PRIO-NAME.done ({"rc", "secs", "ended"}). A step that was running when the
lane stopped has no .done and runs again from the start, so long steps should
resume from their own files. To drop a waiting step, delete its .json.

DIR/lanes.json ({"cpu": {"threads": 6, "nice": 12}, ...}) is read before each
step, so the thread count can change while the lane runs. A lane it doesn't
name gets --threads (trainctl fills in {threads}: this computer's own number).

On a Mac the running step is stopped in one case, so that the computer doesn't run out of
memory: Rust code is being compiled (the rules engine takes up to 14 GB) and more than 12 GB
of swap is in use. It starts again when swap is below 10 GB or the compile is over. A step stopped this way three
times would only go round in circles (the swap in use before it starts leaves it no room), so from then on it waits until
swap is below 10 GB, and status.json says so.

Also on a Mac: with less than 50 GB of disk free the running step is stopped, mtg/tools/make_room.py deletes what mtg/ can
do without, and the step starts again. A step that runs the disk low twice is given up (rc 28), so that the queue
goes on. If the clean-up can't make enough room, the queue waits.

RUN_DIR/STOP: "now" kills the running step's process group; anything else
stops after it. status.json: iter = steps done, note = the running step.
"""
import argparse
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

import make_room

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/tools"))
import trainctl  # noqa: E402

DIR = REPO / "mtg/data.nosync/lab/queue"
WINDOWS = os.name == "nt"
LOW_DISK = "waiting for disk space"
SWAP_STOPS = 3


def pinned(name: str, job: Path, notes: list) -> str:
    """The job's own copy of a program (see "{bin:NAME}" above). NOTES: lines for the step's log."""
    exe = name + (".exe" if WINDOWS else "")
    dest = job / "bin" / exe
    if not dest.exists():
        built = [p for p in (REPO / "mtg/target.nosync" / d / exe for d in ("release", "iter")) if p.exists()]
        if not built:
            sys.exit(f"no {exe} built in mtg/target.nosync")
        try:
            take = trainctl.current_build(name)
        except RuntimeError as e:  # nobody may be here to build: go on, but say it
            take = max(built, key=lambda p: p.stat().st_mtime)
            notes.append(f"NOT THE CODE IN THE CHECKOUTS: {e}")
        dest.parent.mkdir(exist_ok=True)
        tmp = dest.with_name(exe + ".tmp")
        shutil.copy2(take, tmp)
        os.replace(tmp, dest)
    if name in trainctl.ENGINES:
        notes.append(f"{name}: {trainctl.describe(trainctl.built_from(dest))}")
    return str(dest)


def launch(cmd: list, nice: int, **kw) -> subprocess.Popen:
    """The step in a process group of its own, below normal priority."""
    if WINDOWS:
        return subprocess.Popen(cmd, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.BELOW_NORMAL_PRIORITY_CLASS, **kw)
    return subprocess.Popen(["nice", "-n", str(nice), *cmd], start_new_session=True, **kw)


def end(c: subprocess.Popen):
    """Stop a step and everything it started."""
    if WINDOWS:
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(c.pid)], capture_output=True)
        c.wait()
        return
    os.killpg(c.pid, signal.SIGTERM)
    try:
        c.wait(20)
    except subprocess.TimeoutExpired:
        os.killpg(c.pid, signal.SIGKILL)
        c.wait()


def say(*cmd) -> str:
    return subprocess.run(cmd, capture_output=True, text=True).stdout


def swap_gb() -> float:
    m = re.search(r"used = ([\d.]+)M", say("sysctl", "-n", "vm.swapusage")) if sys.platform == "darwin" else None
    return float(m[1]) / 1024 if m else 0.0


def low_disk() -> bool:
    return sys.platform == "darwin" and make_room.free_gb() < make_room.LOW_GB


def no_room(waiting: bool = False) -> str | None:
    """Why this Mac has no room for a step now (see the module's text), or None; `waiting`: it had none before."""
    if sys.platform != "darwin":
        return None
    if low_disk():
        return LOW_DISK
    if swap_gb() > (10 if waiting else 12) and "--crate-name" in say("ps", "-axo", "command="):
        return "waiting for a compile"
    return None


def steps(d: Path):
    return sorted(p for p in d.glob("*.json"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lane", required=True)
    ap.add_argument("--dir", type=Path, default=DIR)
    ap.add_argument("--job", type=Path)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--add")
    ap.add_argument("--prio", type=int, default=50)
    ap.add_argument("--env", action="append", default=[])
    ap.add_argument("--timeout", type=int, default=0, help="seconds; 0: none")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("cmd", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    d = a.dir / a.lane
    d.mkdir(parents=True, exist_ok=True)

    if a.list:
        for p in steps(d):
            f = p.with_suffix(".done")
            print(f"{'done rc=%s %ss' % tuple(json.loads(f.read_text())[k] for k in ('rc', 'secs')) if f.exists() else 'waiting or running':24s} {p.stem}")
        return
    if a.add:
        cmd = a.cmd[1:] if a.cmd[:1] == ["--"] else a.cmd
        if not cmd:
            sys.exit("no command given (put it after --)")
        p = d / f"{a.prio:03d}-{a.add}.json"
        if p.exists():
            sys.exit(f"{p.name} exists: pick another name")
        tmp = p.with_suffix(".tmp")
        tmp.write_text(json.dumps({"name": a.add, "cmd": cmd, "env": dict(e.split("=", 1) for e in a.env), "timeout": a.timeout}, indent=1))
        os.replace(tmp, p)
        print(p)
        return

    job = a.job
    (job / "ppo.pid").write_text(str(os.getpid()))
    stop = job / "STOP"
    halt = {"now": False}
    signal.signal(signal.SIGTERM, lambda *_: halt.update(now=True))
    signal.signal(signal.SIGINT, lambda *_: halt.update(now=True))

    def status(note):
        ps = steps(d)
        st = {"run": job.name, "iter": sum(p.with_suffix(".done").exists() for p in ps), "iters": len(ps),
              "updated": time.strftime("%F %T"), "note": note}
        (job / "status.json.tmp").write_text(json.dumps(st))
        os.replace(job / "status.json.tmp", job / "status.json")

    last = why = None
    cleaned, ran_low, swapped = 0.0, {}, {}
    while not halt["now"]:
        if stop.exists():
            return status("paused")
        todo = [p for p in steps(d) if not p.with_suffix(".done").exists()]
        if not todo:
            if last != "idle":
                status("idle: queue empty")
                last = "idle"
            time.sleep(2)
            continue
        why = no_room(waiting=why is not None)
        if not why and swapped.get(todo[0], 0) >= SWAP_STOPS and swap_gb() > 10:
            why = f"stuck: {todo[0].stem} needs more memory, waiting for swap below 10 GB (restart the Mac to clear it)"
        if why:
            if last != why:
                status(why)
                last = why
            if why == LOW_DISK and time.time() - cleaned > 600:
                try:
                    make_room.make_room(True)
                except Exception as e:  # the queue waits rather than ends
                    print(f"clean-up failed: {e!r}", flush=True)
                cleaned = time.time()
                if not low_disk():
                    continue
            time.sleep(10)
            continue
        p = todo[0]
        s = json.loads(p.read_text())
        lanes = a.dir / "lanes.json"
        lane = (json.loads(lanes.read_text()) if lanes.exists() else {}).get(a.lane, {})

        notes: list = []

        def fill(x):
            for k, v in (("{threads}", str(lane.get("threads", a.threads))), ("{repo}", str(REPO)), ("{py}", sys.executable), ("{run}", str(job.resolve()))):
                x = str(x).replace(k, v)
            return re.sub(r"\{bin:([\w-]+)\}", lambda m: pinned(m[1], job, notes).replace("\\", "/"), x)

        cmd = [fill(c) for c in s["cmd"]]
        status(s["name"])
        last, t0, why = s["name"], time.time(), None
        with open(p.with_suffix(".log"), "a", encoding="utf-8", errors="replace") as lf:
            lf.write(f"# {time.strftime('%F %T')} {' '.join(cmd)}\n" + "".join(f"# {n}\n" for n in dict.fromkeys(notes)))
            lf.flush()
            c = launch(cmd, lane.get("nice", 12), cwd=REPO, env={**os.environ, **{k: fill(v) for k, v in s.get("env", {}).items()}},
                       stdout=lf, stderr=subprocess.STDOUT)
            while c.poll() is None:
                late = s.get("timeout") and time.time() - t0 > s["timeout"]
                why = no_room() if int(time.time()) % 10 == 0 else None
                if late or why or halt["now"] or (stop.exists() and "now" in stop.read_text()):
                    end(c)
                    if why:
                        lf.write(f"# stopped: {why}\n")
                        break
                    if not late:
                        return status("paused")
                    lf.write(f"# stopped: over its {s['timeout']} s limit\n")
                time.sleep(1)
            if why and why != LOW_DISK:
                swapped[p] = swapped.get(p, 0) + 1
            if why == LOW_DISK:
                ran_low[p] = ran_low.get(p, 0) + 1
                cleaned = 0.0  # what it wrote can go now: don't wait for the next try
                if ran_low[p] == 2:
                    why = None
                    c.returncode = 28
                    lf.write("# given up: the disk ran low twice while it ran\n")
            if why:
                continue
            rc = c.returncode
        row = {"rc": rc, "secs": round(time.time() - t0), "ended": time.strftime("%F %T")}
        tmp = p.with_suffix(".done.tmp")
        tmp.write_text(json.dumps(row))
        os.replace(tmp, p.with_suffix(".done"))
        with open(job / "log.jsonl", "a") as f:
            f.write(json.dumps({"step": s["name"], **row}) + "\n")
    status("paused")


if __name__ == "__main__":
    main()
