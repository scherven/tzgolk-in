#!/usr/bin/env python3
"""Several trainctl-job commands one after another, as one trainctl job.

usage: python3.12 selfplay/tools/job_chain.py CHAIN.json --job RUN_DIR

CHAIN.json: {"steps": [{"name": N, "cmd": [...]}, ...]}. In a step's cmd,
{py} is this Python, {threads} the thread count given with --threads, and
{run} the step's own job directory RUN_DIR/steps/N (so each step keeps its
own status.json and log.jsonl). Each step must be resumable and honour
{run}/STOP, as trainctl jobs do. A step is done when its exit code is 0 and
its status.json note says "finished" (or it has no status.json); done steps
are listed in RUN_DIR/chain-done.json and skipped on a rerun.

RUN_DIR/STOP is passed on to the running step ("now": it stops at once;
anything else: at its next checkpoint), and the chain stops after it.
RUN_DIR/status.json: iter = steps done, plus the running step's own note.
A failed step stops the chain (its output is in RUN_DIR/steps/N/out.log).

trainctl job config: {"kind": "job", "iters": N_STEPS, "cmd": ["{py}",
"selfplay/tools/job_chain.py", CHAIN, "--threads", "{threads}", "--job", "{run}"]}.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("chain")
    ap.add_argument("--job", required=True)
    ap.add_argument("--threads", default=str(os.cpu_count()))
    a = ap.parse_args()
    steps = json.loads(Path(a.chain).read_text())["steps"]
    job = Path(a.job)
    (job / "ppo.pid").write_text(str(os.getpid()))
    stop = job / "STOP"
    done_f = job / "chain-done.json"
    done = json.loads(done_f.read_text()) if done_f.exists() else []

    def status(note, extra=None):
        st = {"run": job.name, "iter": len(done), "iters": len(steps), "sec_per_iter": None, "eta_s": None,
              "updated": time.strftime("%F %T"), "note": note, **(extra or {})}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); os.replace(tmp, job / "status.json")

    for s in steps:
        if s["name"] in done:
            continue
        if stop.exists():
            status("paused"); return
        sd = job / "steps" / s["name"]; sd.mkdir(parents=True, exist_ok=True)
        (sd / "STOP").unlink(missing_ok=True)
        cmd = [x.replace("{py}", sys.executable).replace("{threads}", a.threads).replace("{run}", str(sd)) for x in s["cmd"]]
        with open(sd / "out.log", "a") as log:
            log.write(f"--- {time.strftime('%F %T')} {' '.join(cmd)}\n"); log.flush()
            p = subprocess.Popen(cmd, cwd=str(REPO), stdout=log, stderr=subprocess.STDOUT, start_new_session=os.name != "nt")
            passed = False
            try:
                while p.poll() is None:
                    if stop.exists() and not passed:
                        (sd / "STOP").write_text(stop.read_text()); passed = True
                    try:
                        sub = json.loads((sd / "status.json").read_text())
                        status(f"{s['name']}: {sub.get('note', '')} ({sub.get('iter')}/{sub.get('iters')})",
                               {"step": s["name"], "step_iter": sub.get("iter"), "step_iters": sub.get("iters"), "step_eta_s": sub.get("eta_s")})
                    except (OSError, ValueError):
                        status(f"{s['name']}: starting", {"step": s["name"]})
                    time.sleep(5)
            except KeyboardInterrupt:
                (sd / "STOP").write_text("now")
                try:
                    p.wait(60)
                except subprocess.TimeoutExpired:
                    os.killpg(p.pid, signal.SIGKILL) if os.name != "nt" else p.kill()
                status("paused"); return
        try:
            note = json.loads((sd / "status.json").read_text()).get("note", "")
        except (OSError, ValueError):
            note = "finished"
        if p.returncode != 0:
            status(f"{s['name']} failed (exit {p.returncode}); see steps/{s['name']}/out.log"); sys.exit(1)
        if stop.exists() or note not in ("finished", "time budget used", "budget used"):
            status(f"paused in {s['name']} ({note})"); return
        done.append(s["name"])
        tmp = done_f.with_suffix(".tmp"); tmp.write_text(json.dumps(done)); os.replace(tmp, done_f)
        with open(job / "log.jsonl", "a") as f:
            f.write(json.dumps({"iter": len(done), "step": s["name"], "time": time.strftime("%F %T"), "collect_s": 0, "update_s": 0}) + "\n")
    status("finished")


if __name__ == "__main__":
    main()
