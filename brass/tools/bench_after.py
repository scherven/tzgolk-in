#!/usr/bin/env python3
"""Once the given services stop, play each run's newest net 1 vs 3 against a base and a foil.

    python3 selfplay/tools/service.py start brass-bench-after --log brass/data.nosync/bench/after.log -- \\
        /usr/local/bin/python3.12 brass/tools/bench_after.py --wait brass-league,brass-search4p,brass-styles \\
        --runs 4p-league,4p-cont,4p-styles,4p-search --base NET --foil NET [--deals 500] [--out FILE.jsonl]

For each run R (its newest net): R vs 3 x base, base vs 3 x R, R vs 3 x foil.
Rows go to --out as they finish (resumable: done rows are skipped), and a
table is printed at the end. SIGTERM / Ctrl-C stops cleanly between games.
"""

from __future__ import annotations

import argparse
import json
import signal
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUNS = ROOT / "brass" / "data.nosync" / "runs"
PY = "/usr/local/bin/python3.12"
stopping = False


def on_signal(sig, frame):
    global stopping
    stopping = True


def running(name: str) -> bool:
    r = subprocess.run([PY, "selfplay/tools/service.py", "status", name], cwd=ROOT, capture_output=True, text=True)
    return ": running" in r.stdout


def newest(run: str) -> Path | None:
    nets = sorted((RUNS / run / "nets").glob("i*.safetensors"), key=lambda p: int(p.stem[1:]))
    return nets[-1] if nets else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--wait", default="")
    ap.add_argument("--runs", required=True)
    ap.add_argument("--base", required=True)
    ap.add_argument("--foil", required=True)
    ap.add_argument("--deals", type=int, default=500)
    ap.add_argument("--out", default=str(ROOT / "brass/data.nosync/bench/after.jsonl"))
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    for s in filter(None, a.wait.split(",")):
        while running(s):
            if stopping:
                return
            time.sleep(60)
    print(f"{time.strftime('%F %T')} services stopped; benchmarking", flush=True)
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    done = {(r["a"], r["b"]) for r in map(json.loads, out.read_text().splitlines())} if out.exists() else set()
    binp = ROOT / "brass/ai/target/release/brass-sp"
    rows = []
    for run in a.runs.split(","):
        net = newest(run)
        if net is None:
            print(f"{run}: no nets", flush=True)
            continue
        for x, y, what in ((net, a.base, "vs base"), (Path(a.base), str(net), "base vs"), (net, a.foil, "vs foil")):
            if stopping:
                return
            key = (str(x), str(y))
            if key in done:
                continue
            p = subprocess.run([str(binp), "arena", "--a", f"net:{x}", "--b", f"net:{y}", "--deals", str(a.deals),
                                "--players", "4", "--threads", "12", "--seed", "23", "--quiet"],
                               cwd=ROOT, capture_output=True, text=True)
            if p.returncode != 0:
                print(f"arena failed: {p.stderr[-300:]}", flush=True)
                continue
            r = json.loads(p.stdout)
            row = {"run": run, "what": what, "a": str(x), "b": str(y), "margin": r["margin"],
                   "margin_ci95": r["margin_ci95"], "win": r["win"], "when": time.strftime("%F %T")}
            with open(out, "a") as f:
                f.write(json.dumps(row) + "\n")
            print(f"{run:10s} {what:8s} ({Path(x).name} vs 3 x {Path(y).name}): "
                  f"{r['margin']:+5.2f} ± {r['margin_ci95']:.2f}  win {r['win']:.1%}", flush=True)
    print("done", flush=True)


if __name__ == "__main__":
    main()
