#!/usr/bin/env python3
"""Does the search's training target play as well as the search itself?

1 seat of 4p-b i2603 vs 3 x a foil, on the same deals, choosing turn moves by:
raw net, the search's own pick, the improved policy's argmax (the training
target), or that argmax among simulated moves only. One JSON line per match in
--out; finished matches are skipped, so Ctrl-C and rerun is safe.
"""
import argparse, json, subprocess, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INITS = "brass/data.nosync/inits"
NET = f"{INITS}/4p-b-i2603.safetensors"
FOILS = {"4p-a": f"{INITS}/league/4p-a-i2720.safetensors", "4p-b": NET}
OPTS = "sims=16,k=4,turns=10"

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--deals", type=int, default=300)
ap.add_argument("--out", default="brass/data.nosync/bench/search_pick.jsonl")
a = ap.parse_args()
out = ROOT / a.out
done = {(r["pick"], r["foil"], r["deals"]) for r in map(json.loads, out.read_text().splitlines())} if out.exists() else set()
for foil, fp in FOILS.items():
    for pick in ("raw", "search", "target", "visited"):
        if (pick, foil, a.deals) in done or (pick == "raw" and fp == NET):
            continue
        agent = f"net:{NET}" if pick == "raw" else f"search:{NET}@{OPTS},pick={pick}"
        t = time.time()
        p = subprocess.run([str(ROOT / "brass/ai/target/release/brass-sp"), "arena", "--a", agent, "--b", f"net:{fp}",
                            "--deals", str(a.deals), "--players", "4", "--threads", "12", "--seed", "31", "--quiet"],
                           cwd=ROOT, capture_output=True, text=True, check=True)
        r = json.loads(p.stdout)
        with open(out, "a") as f:
            f.write(json.dumps({"pick": pick, "foil": foil, "deals": a.deals, "margin": r["margin"], "ci95": r["margin_ci95"], "win": r["win"]}) + "\n")
        print(f"{pick:8s} vs 3 x {foil}: {r['margin']:+.2f} ± {r['margin_ci95']:.2f}  win {r['win']:.1%}  ({time.time() - t:.0f} s)", flush=True)
