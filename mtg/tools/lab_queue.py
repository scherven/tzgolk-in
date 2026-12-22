#!/usr/bin/env python3
"""One lane of a shared experiment queue, as a trainctl job: commands run one
at a time, so experiments started by different people or agents never compete
for the same processor and their timings stay comparable.

usage: python3.12 mtg/tools/lab_queue.py --lane cpu --job RUN_DIR [--dir DIR]
       python3.12 mtg/tools/lab_queue.py --lane cpu --add NAME [--prio 50]
              [--env K=V ...] [--timeout SECS] -- CMD ...
       python3.12 mtg/tools/lab_queue.py --lane cpu --list

DIR (default mtg/data.nosync/lab/queue)/LANE holds one JSON file per step,
PRIO-NAME.json: {"name", "cmd", "env", "timeout"}. The runner takes the first
by file name that has no result yet (lower prio first), so a more urgent step
can be put in front of waiting ones. In cmd and env values "{threads}" is the
lane's thread count, "{repo}" the repository, "{py}" this Python.

Results, next to the step: PRIO-NAME.log (stdout and stderr) and
PRIO-NAME.done ({"rc", "secs", "ended"}). A step that was running when the
lane stopped has no .done and runs again from the start, so long steps should
resume from their own files. To drop a waiting step, delete its .json.

DIR/lanes.json ({"cpu": {"threads": 6, "nice": 12}, ...}) is read before each
step, so the thread count can change while the lane runs.

RUN_DIR/STOP: "now" kills the running step's process group; anything else
stops after it. status.json: iter = steps done, note = the running step.
"""
import argparse
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DIR = REPO / "mtg/data.nosync/lab/queue"


def steps(d: Path):
    return sorted(p for p in d.glob("*.json"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lane", required=True)
    ap.add_argument("--dir", type=Path, default=DIR)
    ap.add_argument("--job", type=Path)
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

    last = None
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
        p = todo[0]
        s = json.loads(p.read_text())
        lanes = a.dir / "lanes.json"
        lane = (json.loads(lanes.read_text()) if lanes.exists() else {}).get(a.lane, {})
        fill = lambda x: str(x).replace("{threads}", str(lane.get("threads", 6))).replace("{repo}", str(REPO)).replace("{py}", sys.executable)
        cmd = [fill(c) for c in s["cmd"]]
        if os.name != "nt":
            cmd = ["nice", "-n", str(lane.get("nice", 12)), *cmd]
        status(s["name"])
        last, t0, rc = s["name"], time.time(), None
        with open(p.with_suffix(".log"), "a") as lf:
            lf.write(f"# {time.strftime('%F %T')} {' '.join(cmd)}\n")
            lf.flush()
            c = subprocess.Popen(cmd, cwd=REPO, env={**os.environ, **{k: fill(v) for k, v in s.get("env", {}).items()}},
                                 stdout=lf, stderr=subprocess.STDOUT, start_new_session=True)
            while c.poll() is None:
                late = s.get("timeout") and time.time() - t0 > s["timeout"]
                if late or halt["now"] or (stop.exists() and "now" in stop.read_text()):
                    os.killpg(c.pid, signal.SIGTERM)
                    try:
                        c.wait(20)
                    except subprocess.TimeoutExpired:
                        os.killpg(c.pid, signal.SIGKILL)
                        c.wait()
                    if not late:
                        return status("paused")
                    lf.write(f"# stopped: over its {s['timeout']} s limit\n")
                time.sleep(1)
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
