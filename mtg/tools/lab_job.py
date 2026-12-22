#!/usr/bin/env python3
"""A list of experiment steps as one trainctl job (pause / resume from the
dashboard). Written for the heuristic lab (mtg/HEURISTIC_PLAN.md).

usage: python3.12 mtg/tools/lab_job.py STEPS.json --job RUN_DIR

STEPS.json: {"out": DIR, "steps": [STEP, ...]}. "{repo}" and "{out}" are
substituted in every string. ("{py}": this Python.) A step is one of:

- {"name", "rooms": {"agents", "rooms", "seed", "threads", "chunk", "format",
  "bin", "extra": [...]}}: `mtg run` into DIR/NAME.jsonl, `chunk` rooms at a
  time. `run` skips rooms already in the file, so a stopped step resumes
  where it was.
- {"name", "cmd": [...]}: any command; it is done when it exits 0 (marked by
  DIR/NAME.done). Its output goes to DIR/NAME.log. An optional "env":
  {NAME: VALUE} is added to its environment.

RUN_DIR/STOP: "now" kills the running command (a rooms step keeps its
finished rooms), anything else stops after the current chunk or command.
status.json counts steps; log.jsonl has a row per finished chunk or step.

trainctl job config: {"kind": "job", "cmd": ["{py}", "mtg/tools/lab_job.py",
STEPS, "--job", "{run}"]}.
"""
import argparse, json, os, signal, subprocess, sys, time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""


def sub(x, out):
    if isinstance(x, str):
        return x.replace("{repo}", str(REPO)).replace("{out}", str(out)).replace("{py}", sys.executable)
    if isinstance(x, list):
        return [sub(v, out) for v in x]
    if isinstance(x, dict):
        return {k: sub(v, out) for k, v in x.items()}
    return x


def rooms_done(f: Path) -> int:
    if not f.exists():
        return 0
    with open(f) as fh:
        return sum(1 for line in fh if line.strip().endswith("}"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("steps")
    ap.add_argument("--job", required=True)
    a = ap.parse_args()
    job = Path(a.job)
    (job / "ppo.pid").write_text(str(os.getpid()))
    raw = json.loads(Path(a.steps).read_text())
    out = Path(sub(raw["out"], "")); out.mkdir(parents=True, exist_ok=True)
    steps = sub(raw["steps"], out)
    stop = job / "STOP"
    it = 0

    def done(s) -> bool:
        if "rooms" in s:
            return rooms_done(out / f"{s['name']}.jsonl") >= s["rooms"]["rooms"]
        return (out / f"{s['name']}.done").exists()

    def status(note=""):
        st = {"run": job.name, "iter": sum(done(s) for s in steps), "iters": len(steps),
              "updated": time.strftime("%F %T"), "note": note}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); os.replace(tmp, job / "status.json")

    def log(row):
        nonlocal it
        it += 1
        with open(job / "log.jsonl", "a") as f:
            f.write(json.dumps({"iter": it, **row}) + "\n")

    def run(cmd, logf, env=None) -> int:
        """Run cmd; return its exit code, or None if stopped now."""
        with open(logf, "a") as lf:
            p = subprocess.Popen([str(c) for c in cmd], stdout=lf, stderr=subprocess.STDOUT,
                                 env={**os.environ, **(env or {})},
                                 start_new_session=os.name != "nt")
            while p.poll() is None:
                if stop.exists() and "now" in stop.read_text():
                    if os.name == "nt":
                        subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
                    else:
                        os.killpg(p.pid, signal.SIGKILL)
                    p.wait()
                    return None
                time.sleep(2)
            return p.returncode

    status("starting")
    for s in steps:
        if done(s):
            continue
        if "rooms" in s:
            r = s["rooms"]
            f = out / f"{s['name']}.jsonl"
            binary = r.get("bin", str(REPO / f"mtg/target.nosync/iter/mtg{EXE}"))
            while rooms_done(f) < r["rooms"]:
                if stop.exists():
                    return status("paused")
                n = min(r["rooms"], rooms_done(f) + r.get("chunk", 200))
                status(f"{s['name']}: rooms {rooms_done(f)}/{r['rooms']}")
                t0 = time.time()
                cmd = [binary, "run", "--format", r.get("format", "set:FDN"), "--agents", r["agents"], "--rooms", n,
                       "--seed", r.get("seed", 1), "--threads", r.get("threads", 12), "--out", f, *r.get("extra", [])]
                rc = run(cmd, out / f"{s['name']}.log")
                if rc is None:
                    return status("paused")
                if rc != 0:
                    return status(f"{s['name']} failed (exit {rc}); see {s['name']}.log")
                if rooms_done(f) < n:  # rooms failed: rerunning would only fail again
                    return status(f"{s['name']}: only {rooms_done(f)}/{n} rooms finished; see {s['name']}.log")
                log({"step": s["name"], "rooms": rooms_done(f), "collect_s": round(time.time() - t0, 1), "update_s": 0})
        else:
            if stop.exists():
                return status("paused")
            status(f"{s['name']}")
            t0 = time.time()
            rc = run(s["cmd"], out / f"{s['name']}.log", s.get("env"))
            if rc is None:
                return status("paused")
            if rc != 0:
                return status(f"{s['name']} failed (exit {rc}); see {s['name']}.log")
            (out / f"{s['name']}.done").write_text(time.strftime("%F %T"))
            log({"step": s["name"], "collect_s": round(time.time() - t0, 1), "update_s": 0})
    status("paused" if stop.exists() else "finished")


if __name__ == "__main__":
    main()
