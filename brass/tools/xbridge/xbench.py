#!/usr/bin/env python3
"""Periodic outside benchmark: is self-play strength real?

Self-play scores only say how a net does against itself. This plays nets from
the running training runs against an outside opponent, BrassZero (via
bridge.py; their code and checkpoints stay in brass/external.nosync), and
records the result next to the self-play score at the same iteration.

    xbench.py watch  [--every 100] [--deals 10] [--runs 4p-a,4p-b] [--poll 600]
    xbench.py report

`watch` (run it under launchd: see below) benchmarks every kept net whose
iteration is a multiple of --every, oldest first, then polls for new ones.
It exits when the training service has stopped and nothing is left.
Each benchmark: 2 seats ours (argmax) vs 2 seats bz:788 (argmax), --deals
fixed deals (seed 300) x 4 seat rotations, so results compare across nets.
A result file is written only when complete (tmp file, then rename); an
interrupted benchmark is simply redone. SIGTERM / Ctrl-C stop cleanly.

    python3 selfplay/tools/service.py start brass-xbench \\
        --log brass/data.nosync/xbench/xbench.log -- \\
        /usr/local/bin/python3.12 brass/tools/xbridge/xbench.py watch
"""

from __future__ import annotations

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "brass/data.nosync"
RUNS = DATA / "runs"
OUT = DATA / "xbench"
X = ROOT / "brass/external.nosync/brasszero"
BZ = "bz:788"
SEED = 300

stopping = False


def on_signal(sig, frame):
    global stopping
    stopping = True
    print(f"signal {sig}: stopping after the current step", flush=True)


def result_path(run: str, it: int) -> Path:
    return OUT / f"{run}-i{it:05d}.jsonl"


def pending(runs: list[str], every: int) -> list[tuple[str, int, Path]]:
    todo = []
    for run in runs:
        for p in sorted((RUNS / run / "nets").glob("i*.safetensors")):
            it = int(p.stem[1:])
            if it % every == 0 and it > 0 and not result_path(run, it).exists():
                todo.append((run, it, p))
    return sorted(todo, key=lambda t: (t[1], t[0]))


def training_running(services: list[str]) -> bool:
    for name in services:
        r = subprocess.run([sys.executable, str(ROOT / "selfplay/tools/service.py"), "status", name],
                           capture_output=True, text=True)
        if ": running" in r.stdout:
            return True
    return False


def bench(run: str, it: int, net: Path, deals: int) -> bool:
    ours = f"ours:net:{net}"
    tmp = result_path(run, it).with_suffix(".tmp")
    tmp.unlink(missing_ok=True)
    env = dict(os.environ, PYTHONPATH=f"{X}/engine/tools:{X}/training:{X}/players/search",
               OMP_NUM_THREADS="2", MKL_NUM_THREADS="2", VECLIB_MAXIMUM_THREADS="2")
    cmd = [str(X / "training/.venv/bin/python"), str(ROOT / "brass/tools/xbridge/bridge.py"),
           "--seats", ours, BZ, ours, BZ, "--deals", str(deals), "--seed", str(SEED), "--out", str(tmp)]
    print(f"{time.strftime('%H:%M:%S')} {run} i{it}: {deals} deals x 4 rotations vs {BZ}", flush=True)
    p = subprocess.Popen(cmd, env=env, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    aborted = 0
    for line in p.stdout:
        aborted += "ABORTED" in line
        if line.startswith("deal ") or "ABORTED" in line:
            print("   " + line.rstrip(), flush=True)  # the bridge's own progress line
        if stopping:
            p.terminate()
    p.wait()
    if p.returncode == -signal.SIGTERM:
        # `service.py stop` signals every process of the job; if the bridge
        # got it first, treat it as our own stop request.
        on_signal(signal.SIGTERM, None)
    if stopping or p.returncode != 0:
        print(f"   {'stopped' if stopping else 'bridge failed (exit ' + str(p.returncode) + ')'}; will redo", flush=True)
        tmp.unlink(missing_ok=True)
        return False
    result_path(run, it).with_suffix(".meta.json").write_text(json.dumps({"aborted": aborted, "deals": deals, "seed": SEED, "opponent": BZ}))
    tmp.rename(result_path(run, it))
    s = summarise(result_path(run, it))
    print(f"   ours {s['ours_vp']:.1f} VP vs bz {s['bz_vp']:.1f}; margin {s['margin']:+.1f} ± {s['ci']:.1f}; "
          f"ours win {s['win']:.0%} of games; {aborted} aborted; self-play score {fmt(selfplay_score(run, it))}", flush=True)
    return True


def summarise(path: Path) -> dict:
    games = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
    ours_vp, bz_vp, diffs, wins = [], [], [], 0
    for g in games:
        o = [v for s, v in zip(g["seats"], g["vp"]) if s.startswith("ours:")]
        b = [v for s, v in zip(g["seats"], g["vp"]) if not s.startswith("ours:")]
        ours_vp += o
        bz_vp += b
        diffs.append(sum(o) / len(o) - sum(b) / len(b))
        top = max(g["vp"])
        winners = [s for s, v in zip(g["seats"], g["vp"]) if v == top]
        wins += len(winners) == 1 and winners[0].startswith("ours:")
    n = len(diffs)
    m = sum(diffs) / max(1, n)
    sd = (sum((d - m) ** 2 for d in diffs) / max(1, n - 1)) ** 0.5
    return {"games": n, "ours_vp": sum(ours_vp) / max(1, len(ours_vp)), "bz_vp": sum(bz_vp) / max(1, len(bz_vp)),
            "margin": m, "ci": 1.96 * sd / max(1, n) ** 0.5, "win": wins / max(1, n)}


def selfplay_score(run: str, it: int) -> float | None:
    log = RUNS / run / "ppo.log"
    if not log.exists():
        return None
    pat = re.compile(rf"iteration {it}\)[^\n]*?score ([0-9.]+)")
    m = pat.search(log.read_text(errors="ignore"))
    return float(m.group(1)) if m else None


def fmt(x):
    return "–" if x is None else f"{x:.1f}"


def report():
    rows = []
    for p in sorted(OUT.glob("*-i*.jsonl")):
        m = re.match(r"(.+)-i(\d+)\.jsonl$", p.name)
        if not m:
            continue
        run, it = m.group(1), int(m.group(2))
        rows.append((run, it, summarise(p), selfplay_score(run, it)))
    print(f"2 seats ours vs 2 seats {BZ}, both argmax; same deals for every net (seed {SEED})\n")
    print(f"{'run':8s} {'iter':>5s} {'games':>5s} {'self-play':>9s} {'ours VP':>8s} {'bz VP':>6s} {'margin':>14s} {'ours win':>8s}")
    for run, it, s, sp in sorted(rows):
        print(f"{run:8s} {it:5d} {s['games']:5d} {fmt(sp):>9s} {s['ours_vp']:8.1f} {s['bz_vp']:6.1f} "
              f"{s['margin']:+7.1f} ± {s['ci']:4.1f} {s['win']:8.0%}")


def watch(a):
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    OUT.mkdir(parents=True, exist_ok=True)
    runs = a.runs.split(",")
    fails: dict[tuple, int] = {}
    while not stopping:
        # A net that keeps failing (e.g. broken weights) is skipped for the
        # rest of this session, so it can't block the others.
        todo = [t for t in pending(runs, a.every) if fails.get(t[:2], 0) < 3]
        if todo:
            run, it, net = todo[0]
            if not bench(run, it, net, a.deals) and not stopping:
                fails[(run, it)] = fails.get((run, it), 0) + 1
                if fails[(run, it)] == 3:
                    print(f"   {run} i{it} failed 3 times; skipping it", flush=True)
            continue
        if not training_running(a.services.split(",")):
            print("training has stopped and every net is benchmarked; done", flush=True)
            return
        for _ in range(a.poll):
            if stopping:
                break
            time.sleep(1)
    print("stopped", flush=True)


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    w = sub.add_parser("watch")
    w.add_argument("--every", type=int, default=100)
    w.add_argument("--deals", type=int, default=10)
    w.add_argument("--runs", default="4p-a,4p-b,4p-lead")
    w.add_argument("--poll", type=int, default=600)
    w.add_argument("--services", default="brass-4p,brass-lead", help="keep watching while any of these training services runs")
    sub.add_parser("report")
    a = ap.parse_args()
    report() if a.cmd == "report" else watch(a)


if __name__ == "__main__":
    main()
