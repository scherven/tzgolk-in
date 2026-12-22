"""Matches and runs of the credit-lab training tests (this record and 2026-12-22-mtg-credit-qadv-ab).
usage: python report.py   (from the repository root; reads mtg/data.nosync/runs/credit-lab/results and runs/cl-*)"""
import json, math, sys
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg" / "tools"))
from model_tests import read  # win rate of the first side, s.e. over deals
runs, res = REPO / "mtg/data.nosync/runs", REPO / "mtg/data.nosync/runs/credit-lab/results"
for run in sorted(runs.glob("cl-*")):
    f = run / "log.jsonl"
    if not f.exists():
        continue
    rows = [json.loads(l) for l in f.read_text().splitlines() if l.strip()]
    last = rows[-1]
    ev = [(json.loads(p.read_text()).get("win"), p.stem) for p in sorted((run / "eval").glob("*.json"))] if (run / "eval").exists() else []
    print(f"{run.name}: {len(rows)} updates, {sum(r['collect_s'] + r['update_s'] for r in rows) / 60:.0f} min, worst parity {max(r['parity_max_abs'] for r in rows):.1e}, "
          f"critic EV last {last['critic_ev']:.2f}, entropy {last['ent_act']:.2f}/{last['ent_sub']:.2f}, decisions/game {last['dec_per_game']:.0f}"
          + (f", q_corr mean of last 20 {sum(r.get('q_corr', 0) for r in rows[-20:]) / 20:.3f}, q_sd {last.get('q_sd', 0):.3f} of {last.get('d_sd', 0):.3f}" if "q_loss" in last else ""))
    if ev:
        print("   evals:", ev)
for arm in ("g50", "q30", "q00"):
    r = [read(res / f"{arm}-vs-g85-s{s}.jsonl") for s in (1, 2)]
    for s, x in zip((1, 2), r):
        if x:
            print(f"{arm} vs g85, seed {s}: {x['win']:.4f} +- {2 * x['se']:.4f} (2 s.e.), {x['deals']} deals")
    if all(r):
        win, se = sum(x["win"] for x in r) / 2, math.sqrt(sum(x["se"] ** 2 for x in r)) / 2
        v = "better" if win - 0.5 > 2 * se and all(x["win"] > 0.5 for x in r) else "worse" if 0.5 - win > 2 * se and all(x["win"] < 0.5 for x in r) else "no clear difference"
        print(f"{arm} vs g85 pooled: {win:.4f} +- {2 * se:.4f}: {v}")
for p in sorted(res.glob("*-vs-phase-*.jsonl")) + [res / "cq30-vs-cg85-s1.jsonl", res / "q70-vs-g85-s1.jsonl", res / "cg50-vs-cg85-s1.jsonl"]:
    x = read(p)
    if x:
        print(f"{p.stem}: {x['win']:.4f} +- {2 * x['se']:.4f}, {x['deals']} deals")
