#!/usr/bin/env python3.12
"""The games that decide play-steps, by the rule in ../README.md. Resumable; prints the table at the end.

  verdict.py [--from 550] [--threads 14] [--read]          on the Mac, engine 0.146
  verdict.py --job RUN_DIR [--threads 16]                  as a trainctl job (also on the PC): waits until play-steps has
      done its last iteration, plays with this computer's newest build (copied to RUN_DIR/bin) and its own card data
      against the averaged net in RUN_DIR; results and result.txt in RUN_DIR; RUN_DIR/STOP ends it, a restart goes on

Candidate: the average of the nets saved from iteration --from on. Every arena is played on both seats of each deal;
where two players meet the same opponent they get the same deals, so their difference is paired.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

REPO = next(p for p in Path(__file__).resolve().parents if (p / "selfplay").is_dir() and (p / "mtg").is_dir())
DATA = REPO / "mtg/data.nosync"
RUN, OUT = DATA / "runs/play-steps", DATA / "lab/play-steps-verdict"
C08 = DATA / "runs/bridge-play/nets/i01960.safetensors"
AVG = DATA / "lab/nets/avg-1060-1960.safetensors"
ENV = {"MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(DATA / "runs/bridge/decks/current.jsonl"), "MTG_PHASE": str(DATA / "lab/phase-data-1216")}


def status(i, n, note):
    print(time.strftime("%F %T"), note, flush=True)
    tmp = OUT / "status.json.tmp"
    tmp.write_text(json.dumps({"run": OUT.name, "iter": i, "iters": n, "updated": time.strftime("%F %T"), "note": note}))
    os.replace(tmp, OUT / "status.json")


def halt(job, child=None):
    """In a job: end here when RUN_DIR/STOP is there (every game is on disk)."""
    if job and (OUT / "STOP").exists():
        if child:
            child.terminate()
            child.wait()
        status(0, 1, "stopped")
        sys.exit()


def by_deal(name):
    """{deal: mean result of player A over its two seats, 1 = win} of the deals that have both games."""
    d = {}
    for line in open(OUT / f"{name}.jsonl"):
        try:
            r = json.loads(line)
        except ValueError:
            continue
        d.setdefault(r["deal"], {})[r["a_seat"]] = (r["scores"][r["a_seat"]] + 1) / 2
    return {k: (v[0] + v[1]) / 2 for k, v in d.items() if len(v) == 2}


def mean(x):
    x = np.asarray(x, float)
    return x.mean(), 1.96 * x.std(ddof=1) / len(x) ** 0.5


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--from", dest="first", type=int, default=550)
    ap.add_argument("--threads", type=int, default=14)
    ap.add_argument("--read", action="store_true", help="only read the games that are there")
    ap.add_argument("--job", type=Path)
    ap.add_argument("--scale", type=float, default=1, help="share of the deals (to try the script)")
    a = ap.parse_args()
    global OUT, AVG
    binary, env = DATA / "lab/bin/mtg-play13", {**os.environ, **ENV}
    if a.job:
        OUT, AVG = a.job, a.job / "avg-1060-1960.safetensors"
        (OUT / "ppo.pid").write_text(str(os.getpid()))
        env.pop("MTG_PHASE")
        exe = "mtg-play.exe" if os.name == "nt" else "mtg-play"
        binary = OUT / "bin" / exe
        if not binary.exists():
            binary.parent.mkdir(exist_ok=True)
            shutil.copy2(REPO / "mtg/target.nosync/release" / exe, binary)
        status(0, 1, "waiting for play-steps")
        while True:
            halt(a.job)
            try:
                s = json.loads((RUN / "status.json").read_text())
                if s["iter"] >= s["iters"] or a.scale < 1:
                    break
            except (OSError, ValueError, KeyError):
                pass
            time.sleep(20)
        time.sleep(120 if a.scale == 1 else 0)  # its last net and evaluation
    OUT.mkdir(exist_ok=True)
    new = OUT / f"avg-from-{a.first}.safetensors"
    arenas = [("new-c08", new, f"net:{C08}", 2000, 9600), ("new-avg", new, f"net:{AVG}", 2000, 9601),
              ("new-phase", new, "bot:phase", 400, 9300), ("c08-phase", C08, "bot:phase", 400, 9300), ("avg-phase", AVG, "bot:phase", 400, 9300),
              ("new-heuristic", new, "bot:heuristic", 1000, 9700), ("c08-heuristic", C08, "bot:heuristic", 1000, 9700)]
    if not a.read:
        if not new.exists():
            nets = [p for p in sorted((RUN / "nets").glob("i*.safetensors")) if int(p.stem[1:]) >= a.first]
            print(f"average of {len(nets)} nets, {nets[0].stem} to {nets[-1].stem}", flush=True)
            subprocess.run([sys.executable, REPO / "mtg/tools/avg_nets.py", new, *nets], check=True)
        for i, (name, x, y, deals, seed) in enumerate(arenas):
            if a.job:
                status(i, len(arenas), name)
            c = subprocess.Popen([binary, "arena", "--a", f"net:{x}", "--b", y, "--deals", str(max(2, int(deals * a.scale))), "--players", "2", "--threads",
                                  str(a.threads), "--seed", str(seed), "--quiet", "--resume", "--results", OUT / f"{name}.jsonl"], env=env)
            while c.poll() is None:
                halt(a.job, c)
                time.sleep(1)
            if c.returncode:
                if a.job:
                    status(i, len(arenas), f"{name} failed with code {c.returncode}")
                sys.exit(c.returncode)
    r = {n: by_deal(n) for n, *_ in arenas if (OUT / f"{n}.jsonl").exists()}
    lines = []
    for n, d in r.items():
        lines.append(f"{n:15s} {len(d):5d} deals from both seats: win {mean(list(d.values()))[0]:.3f} +-{mean(list(d.values()))[1]:.3f}")
    for p, q in (("new-phase", "c08-phase"), ("new-phase", "avg-phase"), ("new-heuristic", "c08-heuristic")):
        if p in r and q in r:
            k = sorted(set(r[p]) & set(r[q]))
            m, w = mean([r[p][i] - r[q][i] for i in k])
            lines.append(f"{p} minus {q}, {len(k)} shared deals: {m:+.3f} +-{w:.3f}")
    print("\n".join(lines))
    if a.job:
        (OUT / "result.txt").write_text("\n".join(lines) + "\n")
        status(len(arenas), len(arenas), "done")


if __name__ == "__main__":
    main()
