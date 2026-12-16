#!/usr/bin/env python3
"""The final 4-player core statistics, unattended, after a run's lr anneal:

    nohup python3 tools/final_stats.py --run ppo4 --until 2420 >> data/experiments/final-4p/log.txt 2>&1 &

Steps (each resumes; finished steps are recorded in DIR/state.json, so a
rerun after Ctrl-C or a crash continues where it stopped):
  wait     until the run's log reaches iteration --until (checks every 5 min)
  stop     Ctrl-C the run (it saves and exits after its current iteration)
  freeze   copy the run's latest net to DIR/net.safetensors
  collect  --games self-play games of that net, bird log only (DIR/birds/)
  rank     bird ranking -> data/birdrank/value/RUN-final.*, compared with the references
  stats    tools/game_stats.py -> data/birdrank/stats/RUN-final.*
  probes   tools probe, one kind at a time (DIR/probe-KIND.jsonl, gzipped when done)
  report   tools/probe_stats.py -> data/birdrank/probes/RUN-final.*
"""

from __future__ import annotations

import argparse
import gzip
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROBES = [("action", 40000), ("gift", 40000), ("habitat", 30000), ("draw", 20000),
          ("dice", 20000), ("bonus", 20000), ("brown", 10000)]
REFS = ["ppo1-2p", "bmb-2p", "pilot-c2c-g25", "old:v2-core-c2c/gen0025"]


def log(msg):
    print(time.strftime("%F %T"), msg, flush=True)


def run(cmd):
    log("run: " + " ".join(map(str, cmd)))
    p = subprocess.Popen([str(c) for c in cmd], cwd=ROOT)
    try:
        rc = p.wait()
    except KeyboardInterrupt:
        p.send_signal(signal.SIGINT)  # the child stops cleanly too (kill -INT on this process alone)
        p.wait()
        raise
    if rc != 0:
        raise SystemExit(f"final_stats: step failed (rc {rc}); rerun to resume")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", default="ppo4")
    ap.add_argument("--until", type=int, required=True, help="iteration to stop training at")
    ap.add_argument("--dir", default="data/experiments/final-4p")
    ap.add_argument("--games", type=int, default=400000)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--probe-scale", type=float, default=1.0, help="multiply the probe counts (tests)")
    a = ap.parse_args()
    d = ROOT / a.dir
    d.mkdir(parents=True, exist_ok=True)
    st_path = d / "state.json"
    st = json.loads(st_path.read_text()) if st_path.exists() else {"done": []}

    def done(step):
        st["done"].append(step)
        tmp = st_path.with_suffix(".tmp")
        tmp.write_text(json.dumps(st, indent=1))
        tmp.replace(st_path)
        log(f"step {step} done")

    rd = ROOT / "data" / "runs" / a.run
    name = f"{a.run}-final"
    try:
        if "wait" not in st["done"]:
            while True:
                lines = (rd / "log.jsonl").read_text().splitlines()
                it = json.loads(lines[-1])["iter"] if lines else 0
                if it >= a.until:
                    break
                log(f"waiting: {a.run} at iteration {it} of {a.until}")
                time.sleep(300)
            done("wait")
        if "stop" not in st["done"]:
            pid_f = rd / "ppo.pid"
            if pid_f.exists():
                pid = int(pid_f.read_text().strip())
                try:
                    os.kill(pid, signal.SIGINT)
                    log(f"sent Ctrl-C to {a.run} (pid {pid})")
                    while True:
                        os.kill(pid, 0)
                        time.sleep(10)
                except ProcessLookupError:
                    pass
            done("stop")
        net = d / "net.safetensors"
        if "freeze" not in st["done"]:
            nets = sorted((rd / "nets").glob("i*.safetensors"))
            shutil.copy2(nets[-1], net)
            st["net_from"] = str(nets[-1].name)
            done("freeze")
        if "collect" not in st["done"]:
            run([sys.executable, "tools/bird_value.py", "collect", "--net", net, "--dir", d / "birds",
                 "--games", a.games, "--threads", a.threads, "--seed", 101, "--chunk", min(20000, a.games)])
            done("collect")
        if "rank" not in st["done"]:
            run([sys.executable, "tools/bird_value.py", "rank", "--files", d / "birds", "--out", name, "--show", 20])
            with open(d / "compare.txt", "w") as f:
                subprocess.run([sys.executable, "tools/bird_value.py", "compare", name, *REFS], cwd=ROOT, stdout=f)
            done("rank")
        if "stats" not in st["done"]:
            run([sys.executable, "tools/game_stats.py", "report", "--files", d / "birds", "--out", name])
            done("stats")
        for kind, n in PROBES:
            step = f"probe-{kind}"
            if step in st["done"]:
                continue
            f = d / f"probe-{kind}.jsonl"
            run([ROOT / "target-plan" / "release" / "probe", "--net", net, "--kind", kind, "--probes", max(1, int(n * a.probe_scale)),
                 "--threads", a.threads, "--seed", 202, "--out", f])
            with open(f, "rb") as src, gzip.open(f.with_suffix(".jsonl.gz.tmp"), "wb") as dst:
                shutil.copyfileobj(src, dst)
            f.with_suffix(".jsonl.gz.tmp").replace(f.with_suffix(".jsonl.gz"))
            f.unlink()
            done(step)
        if "report" not in st["done"]:
            run([sys.executable, "tools/probe_stats.py", "report", "--files", *sorted(d.glob("probe-*.jsonl.gz")), "--out", name])
            done("report")
    except KeyboardInterrupt:
        log("interrupted; rerun the same command to resume")
        return 130
    log("all done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
