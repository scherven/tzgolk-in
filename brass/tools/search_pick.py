#!/usr/bin/env python3
"""Does the search's training target play as well as the search itself?

1 seat of --net (default 4p-b i2603) vs 3 x a foil, on the same deals, choosing turn moves by:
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
STYLES = "brass/data.nosync/runs/4p-styles/nets/i03375.safetensors"
NETS = {**FOILS, "4p-styles": STYLES}

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--deals", type=int, default=300)
ap.add_argument("--out", default="brass/data.nosync/bench/search_pick.jsonl")
ap.add_argument("--net", default="4p-b", choices=NETS)
ap.add_argument("--foils", default="4p-a,4p-b")
ap.add_argument("--picks", default="raw,search,target,visited")
ap.add_argument("--sims", type=int, default=16)
a = ap.parse_args()
net, opts = NETS[a.net], f"sims={a.sims},k=4,turns=10"
key = lambda r: (r.get("net", "4p-b"), r["pick"], 0 if r["pick"] == "raw" else r.get("sims", 16), r["foil"], r["deals"])
out = ROOT / a.out
done = {key(r) for r in map(json.loads, out.read_text().splitlines())} if out.exists() else set()
for foil in a.foils.split(","):
    fp = NETS[foil]
    for pick in a.picks.split(","):
        row = {"net": a.net, "pick": pick, "sims": a.sims, "foil": foil, "deals": a.deals}
        if key(row) in done or (pick == "raw" and fp == net):
            continue
        agent = f"net:{net}" if pick == "raw" else f"search:{net}@{opts},pick={pick}"
        t = time.time()
        p = subprocess.run([str(ROOT / "brass/ai/target/release/brass-sp"), "arena", "--a", agent, "--b", f"net:{fp}",
                            "--deals", str(a.deals), "--players", "4", "--threads", "12", "--seed", "31", "--quiet"],
                           cwd=ROOT, capture_output=True, text=True, check=True)
        r = json.loads(p.stdout)
        with open(out, "a") as f:
            f.write(json.dumps({**row, "margin": r["margin"], "ci95": r["margin_ci95"], "win": r["win"]}) + "\n")
        print(f"{a.net} {pick:8s} {a.sims:3d} sims vs 3 x {foil}: {r['margin']:+.2f} ± {r['margin_ci95']:.2f}  win {r['win']:.1%}  ({time.time() - t:.0f} s)", flush=True)
