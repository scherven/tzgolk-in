#!/usr/bin/env python3
"""Write the data files behind the claude.ai "Wingspan Training" dashboard
(IMPROVEMENT-PLAN.md §4), one JSON file per dataset, each `{rows, meta}`:

    python3 tools/dashboard_export.py OUTDIR

  heuristics.json   scores of the players that need no net (experiment log rows T0-heur-*)
  references.json   earlier measurements kept for comparison (fixed numbers, from the all4 run)
  bench.json        frozen benchmark dataset generation progress
  runs.json         training runs, one row per finished generation
  experiments.json  the whole experiment log

Read-only on the training data. The files are uploaded to the dashboard by hand
or by a scheduled check-in.
"""

from __future__ import annotations

import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import snapshot  # noqa: E402

# Measured in the all4 run on 2026-12-01 (4 players, every set; that run's data
# was deleted). Fixed numbers, shown only as context.
REFERENCES = [
    {"player": "rollout search (mcts:200:rollout)", "mean_points": 88.0, "note": "3 seats of the all4 gen-1 arena; win share n/a (it was the baseline)", "source": "all4 gen1 arena, 200 games"},
    {"player": "gen-1 net + search (mcts:200, mix 0.5)", "mean_points": 83.0, "note": "one seat vs 3 rollout searchers; win share 0.302 ± 0.06", "source": "all4 gen1 arena, 200 games"},
    {"player": "gen-1 net, no search (policy:gen1)", "mean_points": 61.2, "note": "one seat vs 3 random players; win share 0.556", "source": "800 games"},
    {"player": "gen-2 net, no search (policy:gen2)", "mean_points": 53.8, "note": "one seat vs 3 random players; win share 0.406", "source": "800 games"},
]


def label(agent: str) -> str:
    if agent == "random":
        return "random"
    if agent == "greedy3":
        return "greedy3 (ε 0)"
    if agent.startswith("greedy3:"):
        return f"greedy3 (ε {agent.split(':', 1)[1]})"
    if agent == "greedy2":
        return "food-aware (ε 0)"
    if agent.startswith("greedy2:"):
        return f"food-aware (ε {agent.split(':', 1)[1]})"
    if agent == "greedy":
        return "greedy (ε 0)"
    if agent.startswith("greedy:"):
        return f"greedy (ε {agent.split(':', 1)[1]})"
    return agent


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    out.mkdir(parents=True, exist_ok=True)
    snap = snapshot.snapshot()
    now = snap["updated"]
    heur = []
    for e in snap["experiments"]:
        if not str(e.get("id", "")).startswith("T0-heur-"):
            continue
        ag = e.get("agents") or {}
        c, b = ag.get("candidate", ""), ag.get("baseline", "")
        heur.append({
            "player": label(c), "agent": c,
            "table": "4 of the same" if c == b else f"vs 3 × {label(b)}",
            "mean_points": round(e.get("candidate_mean_score") or 0, 2), "ci95": e.get("ci"),
            "table_mean": round(e.get("table_mean_score") or 0, 2),
            "win_share": round(e.get("win_share") or 0, 3), "win_ci95": round(e.get("win_share_ci95") or 0, 3),
            "games": int((e.get("n") or 0) * 4), "commit": e.get("commit"), "measured": e.get("when"),
        })
    bench = []
    for d in snap["bench"]:
        bench.append({"dataset": d["name"], "agent": d["agent"], "games": d["games"], "target": d["target"],
                      "pct": round(100 * d["games"] / d["target"], 1) if d["target"] else 0,
                      "per_hour": round(d["per_hour"] or 0), "eta_hours": d["eta_h"], "done": d["done"],
                      "test_games": d["parts"]["test"]["games"], "train_games": d["parts"]["train"]["games"],
                      "updated": now})
    runs = []
    for r in snap["runs"]:
        for g in r["generations"]:
            runs.append({"run": r["name"], "alive": r["alive"], **{k: v for k, v in g.items() if k != "panel"}})
    exps = [{k: e.get(k) for k in ("when", "id", "tier", "hypothesis", "flag", "baseline", "metric", "result", "ci",
                                     "threshold", "decision", "commit")} for e in snap["experiments"]]
    files = {
        "heuristics.json": {"rows": heur, "meta": [{"label": "Made by", "value": "tools/dashboard_export.py from data/experiments/log.jsonl"},
                                                    {"label": "Exported", "value": now}]},
        "references.json": {"rows": REFERENCES, "meta": [{"label": "Note", "value": "Fixed numbers from the deleted all4 run, 2026-12-01"}]},
        "bench.json": {"rows": bench, "meta": [{"label": "Exported", "value": now}, {"label": "Disk free", "value": f"{snap['disk_free_gb']} GB"}]},
        "runs.json": {"rows": runs, "meta": [{"label": "Exported", "value": now}]},
        "experiments.json": {"rows": exps, "meta": [{"label": "Exported", "value": now}]},
    }
    for name, doc in files.items():
        (out / name).write_text(json.dumps(doc, indent=1))
    print(json.dumps({k: len(v["rows"]) for k, v in files.items()}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
