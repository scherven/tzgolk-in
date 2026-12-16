#!/usr/bin/env python3
"""Strength of several runs' checkpoints at equal iterations.

1 seat of each checkpoint vs 3 x 4p-b i2603 and 3 x 4p-a, same deals for all.
    run_curve.py 4p-cont 4p-styles --at 300,600,900,1110 [--deals 4000]
One JSON line per match in --out; finished matches are skipped, so Ctrl-C and
rerun is safe. Checkpoints that don't exist yet are skipped too.
"""
import argparse, json, subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
D = "brass/data.nosync"
FOILS = {"4p-b": f"{D}/inits/4p-b-i2603.safetensors", "4p-a": f"{D}/inits/league/4p-a-i2720.safetensors"}

ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("runs", nargs="+")
ap.add_argument("--at", default="300,600,900,1000,1050,1110")
ap.add_argument("--deals", type=int, default=4000)
ap.add_argument("--threads", type=int, default=12)
ap.add_argument("--out", default=f"{D}/bench/run_curve.jsonl")
a = ap.parse_args()
out = ROOT / a.out
rows = [json.loads(l) for l in out.read_text().splitlines()] if out.exists() else []
got = {(r["run"], r["iter"], r["foil"], r["deals"]): r for r in rows}
its = [int(x) for x in a.at.split(",")]
for foil, fp in FOILS.items():
    print(f"\nvs 3 x {foil}, {a.deals} deals\n" + " iter" + "".join(f"{r:>18s}" for r in a.runs))
    tot = {r: [] for r in a.runs}
    for it in its:
        line = f"{it:5d}"
        for run in a.runs:
            net = ROOT / D / "runs" / run / "nets" / f"i{it:05d}.safetensors"
            k = (run, it, foil, a.deals)
            if k not in got and net.exists():
                p = subprocess.run([str(ROOT / "brass/ai/target/release/brass-sp"), "arena", "--a", f"net:{net}",
                                    "--b", f"net:{fp}", "--deals", str(a.deals), "--players", "4",
                                    "--threads", str(a.threads), "--seed", "77", "--quiet"],
                                   cwd=ROOT, capture_output=True, text=True, check=True)
                r = json.loads(p.stdout)
                got[k] = {"run": run, "iter": it, "foil": foil, "deals": a.deals,
                          "margin": r["margin"], "ci95": r["margin_ci95"], "win": r["win"]}
                with open(out, "a") as f:
                    f.write(json.dumps(got[k]) + "\n")
            r = got.get(k)
            line += f"{r['margin']:+10.2f} ± {r['ci95']:.2f} " if r else f"{'-':>18s}"
            if r:
                tot[run].append(r["margin"])
        print(line, flush=True)
    print(" mean" + "".join(f"{sum(v) / len(v):+10.2f}        " if v else f"{'-':>18s}" for v in tot.values()))
