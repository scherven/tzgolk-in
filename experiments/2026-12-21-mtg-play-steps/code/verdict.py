#!/usr/bin/env python3.12
"""The games that decide play-steps, by the rule in ../README.md. Resumable; prints the table at the end.

  verdict.py [--from 550] [--threads 14] [--read]

Candidate: the average of the nets saved from iteration --from on. Every arena is played on both seats of each deal;
where two players meet the same opponent they get the same deals, so their difference is paired.
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[3]
DATA = REPO / "mtg/data.nosync"
RUN, OUT = DATA / "runs/play-steps", DATA / "runs/play-steps/verdict"
C08 = DATA / "runs/bridge-play/nets/i01960.safetensors"
AVG = DATA / "lab/nets/avg-1060-1960.safetensors"
ENV = {"MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(DATA / "runs/bridge/decks/current.jsonl"), "MTG_PHASE": str(DATA / "lab/phase-data-1216")}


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
    a = ap.parse_args()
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
        for name, x, y, deals, seed in arenas:
            subprocess.run([DATA / "lab/bin/mtg-play13", "arena", "--a", f"net:{x}", "--b", y, "--deals", str(deals), "--players", "2", "--threads", str(a.threads),
                            "--seed", str(seed), "--quiet", "--resume", "--results", OUT / f"{name}.jsonl"], env={**os.environ, **ENV}, check=True)
    r = {n: by_deal(n) for n, *_ in arenas if (OUT / f"{n}.jsonl").exists()}
    for n, d in r.items():
        print(f"{n:15s} {len(d):5d} deals from both seats: win {mean(list(d.values()))[0]:.3f} +-{mean(list(d.values()))[1]:.3f}")
    for p, q in (("new-phase", "c08-phase"), ("new-phase", "avg-phase"), ("new-heuristic", "c08-heuristic")):
        if p in r and q in r:
            k = sorted(set(r[p]) & set(r[q]))
            m, w = mean([r[p][i] - r[q][i] for i in k])
            print(f"{p} minus {q}, {len(k)} shared deals: {m:+.3f} +-{w:.3f}")


if __name__ == "__main__":
    main()
