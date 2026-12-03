#!/usr/bin/env python3
"""Every training run at a glance, and the bird ratings made for each.

    python3 tools/runs.py            # table of runs
    python3 tools/runs.py --json     # the same as JSON (also written to data/runs/registry.json)

Reads data/runs/*/config.json, status.json and ledger.jsonl, the benchmark
data each run needs (data/bench/), and data/birdrank/index.json
(tools/bird_rank.py). Nothing here starts or stops a run. Why each run exists
and how it differs from the others is in RUNS.md.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"


def alive(pid) -> bool:
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, ValueError, TypeError):
        return False


def bench_ready(d: str) -> str:
    """'ready', 'partial (N)' or 'missing' for a benchmark data folder."""
    p = ROOT / d
    top = p.parent
    if (top / "DONE").exists():
        return "ready"
    if p.exists():
        n = sum(1 for _ in p.glob("*"))
        return f"making ({n} files)"
    return "missing"


def run_row(d: Path, ratings: list[dict]) -> dict:
    c = json.loads((d / "config.json").read_text())
    st = {}
    if (d / "status.json").exists():
        try:
            st = json.loads((d / "status.json").read_text())
        except ValueError:
            pass
    ledger = []
    if (d / "ledger.jsonl").exists():
        for line in (d / "ledger.jsonl").read_text().splitlines():
            try:
                ledger.append(json.loads(line))
            except ValueError:
                pass
    pid = (d / "supervisor.pid").read_text().strip() if (d / "supervisor.pid").exists() else None
    if (d / "STOP").exists():
        state = "stopped (STOP)"
    elif pid and alive(pid):
        state = "running"
    elif ledger or st:
        state = "not running"
    else:
        state = "set up, not started"
    best = st.get("best") or "rollout"
    vs_rollout = None
    for r in ledger:
        if f"gen{r['gen']:04d}" == best and r.get("anchor"):
            a = r["anchor"]
            vs_rollout = {"win_share": a.get("win_share"), "ci95": a.get("win_share_ci95"),
                          "points": a.get("points_vs_baseline")}
    needs = [*c.get("reservoir", []), *([c["panel_test_dir"]] if c.get("panel") and c.get("panel_test_dir") else [])]
    return {
        "run": d.name,
        "sets": c.get("sets"),
        "state": state,
        "generations": len(ledger),
        "accepted": sum(1 for r in ledger if r.get("accepted")),
        "best": best,
        "best_vs_rollout": vs_rollout,
        "last_generation": ledger[-1]["when"] if ledger else None,
        "net": f"w{c.get('width')} b{c.get('blocks')}",
        "sims": c.get("sims"),
        "bench": {n: bench_ready(n) for n in needs},
        "ratings": [r for r in ratings if r.get("run") == d.name],
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    try:
        ratings = json.loads((DATA / "birdrank" / "index.json").read_text())["ratings"]
    except (OSError, ValueError, KeyError):
        ratings = []
    rows = [run_row(d, ratings) for d in sorted((DATA / "runs").iterdir()) if (d / "config.json").exists()]
    doc = {"made": time.strftime("%Y-%m-%d %H:%M"), "runs": rows}
    tmp = DATA / "runs" / "registry.json.tmp"
    tmp.write_text(json.dumps(doc, indent=1))
    os.replace(tmp, DATA / "runs" / "registry.json")
    if a.json:
        print(json.dumps(doc, indent=1))
        return 0
    for r in rows:
        v = r["best_vs_rollout"]
        vs = f"{v['win_share']:.3f}±{v['ci95']:.3f}" if v and v.get("win_share") is not None else "-"
        print(f"{r['run']:10s} {r['state']:20s} sets {r['sets']}")
        print(f"{'':10s} {r['generations']} generations, {r['accepted']} accepted, best {r['best']}, "
              f"best vs rollout {vs}; {r['net']}, {r['sims']} sims")
        missing = {k: s for k, s in r["bench"].items() if s != "ready"}
        if missing:
            print(f"{'':10s} benchmark data needed: " + ", ".join(f"{k} ({s})" for k, s in missing.items()))
        for g in r["ratings"]:
            print(f"{'':10s} bird ratings: {g['net']}, {g['games']} games ({g['made']})")
        if not r["ratings"]:
            print(f"{'':10s} bird ratings: none yet")
    return 0


if __name__ == "__main__":
    sys.exit(main())
