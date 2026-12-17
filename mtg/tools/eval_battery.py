#!/usr/bin/env python3
"""A list of draft_eval.py runs as one trainctl job (pause / resume from the
dashboard).

usage: python3.12 mtg/tools/eval_battery.py ARMS.json --job RUN_DIR

ARMS.json: {"out": DIR, "judge": NET, "arms": [{"name", "spec", "env": {...}
(e.g. MTG_DECK_MODEL, MTG_SEARCH_HIDE_POOLS), "args": [extra draft_eval
args]}, ...]}. Each arm writes DIR/NAME/ (draft_eval keeps finished steps);
an arm with result.json is skipped. RUN_DIR/STOP stops after the current
arm, "now" at once (the arm's unfinished step is redone on resume).
RUN_DIR/status.json counts arms; log.jsonl has one row per finished arm with
its result.

trainctl job config: {"kind": "job", "cmd": ["{py}", "mtg/tools/eval_battery.py",
ARMS, "--job", "{run}"], "iters": N_ARMS}.
"""
import argparse, json, os, subprocess, sys, time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("arms")
    ap.add_argument("--job", required=True)
    a = ap.parse_args()
    cfg = json.loads(Path(a.arms).read_text())
    job = Path(a.job)
    (job / "ppo.pid").write_text(str(os.getpid()))
    out = Path(cfg["out"]); out.mkdir(parents=True, exist_ok=True)
    arms = cfg["arms"]
    stop = job / "STOP"
    t_start, secs = time.time(), []

    def status(note=""):
        done = sum((out / x["name"] / "result.json").exists() for x in arms)
        spa = sum(secs) / len(secs) if secs else None
        st = {"run": job.name, "iter": done, "iters": len(arms), "sec_per_iter": spa,
              "eta_s": (len(arms) - done) * spa if spa else None, "updated": time.strftime("%F %T"), "note": note}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); os.replace(tmp, job / "status.json")

    status("starting")
    for x in arms:
        d = out / x["name"]
        if (d / "result.json").exists():
            continue
        if stop.exists():
            break
        status(f"running {x['name']}")
        t0 = time.time()
        env = dict(os.environ, **{k: str(v).replace("{repo}", str(REPO)) for k, v in x.get("env", {}).items()})
        cmd = [sys.executable, str(REPO / "mtg/tools/draft_eval.py"), str(d), x["spec"].replace("{repo}", str(REPO)),
               cfg["judge"].replace("{repo}", str(REPO)), *x.get("args", [])]
        with open(job / "arms.log", "a") as log:
            p = subprocess.Popen(cmd, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=os.name != "nt")
            while p.poll() is None:
                if stop.exists() and "now" in stop.read_text():
                    if os.name == "nt":  # the whole tree: draft_eval and its arena binary
                        subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
                    else:
                        import signal
                        os.killpg(p.pid, signal.SIGKILL)
                    p.wait()
                    status("paused")
                    return
                time.sleep(3)
        if p.returncode == 0 and (d / "result.json").exists():
            secs.append(time.time() - t0)
            r = json.loads((d / "result.json").read_text())
            with open(job / "log.jsonl", "a") as f:
                f.write(json.dumps({"iter": sum((out / y["name"] / "result.json").exists() for y in arms), "arm": x["name"],
                                    "predicted_margin": r["predicted_margin"], "arm_win": r["arm_win"], "ci95": r["ci95"],
                                    "collect_s": round(time.time() - t0, 1), "update_s": 0}) + "\n")
        else:
            status(f"{x['name']} failed (exit {p.returncode}); see arms.log")
            return
    status("paused" if stop.exists() else "finished")


if __name__ == "__main__":
    main()
