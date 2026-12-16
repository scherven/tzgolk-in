#!/usr/bin/env python3
"""Write the data files behind the claude.ai "Wingspan Training" dashboard
(IMPROVEMENT-PLAN.md §4), one JSON file per dataset, each `{rows, meta}`:

    python3 tools/dashboard_export.py OUTDIR

  heuristics.json   scores of the players that need no net (experiment log rows T0-heur-*)
  references.json   earlier measurements kept for comparison (fixed numbers, from the all4 run)
  bench.json        frozen benchmark dataset generation progress
  runs.json         training runs, one row per finished generation
  experiments.json  the whole experiment log
  progress.json     the generation each live run is building: stage, how far, ETA

Read-only on the training data. The files are uploaded to the dashboard by hand
or by a scheduled check-in.
"""

from __future__ import annotations

import json
import re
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


STAGES = ["self-play", "train", "export", "arena", "panel", "publish"]
# Rough share of a generation's time per stage (gen 1 of v2a), for the overall bar.
STAGE_WEIGHT = {"self-play": 0.70, "train": 0.08, "export": 0.01, "arena": 0.15, "panel": 0.05, "publish": 0.01}


def lines(p: Path) -> int:
    try:
        with open(p, "rb") as f:
            return sum(1 for _ in f)
    except OSError:
        return 0


def jl_last(p: Path) -> dict:
    try:
        ls = [l for l in p.read_text().splitlines() if l.strip()]
        return json.loads(ls[-1]) if ls else {}
    except (OSError, ValueError):
        return {}


def run_progress(r: dict) -> dict | None:
    """Where run r is inside the generation it is building (read-only on its files)."""
    d = snapshot.RUNS / r["name"]
    c = r["config"] or {}
    try:
        out = (d / "supervisor.out").read_text(errors="replace").splitlines()
    except OSError:
        return None
    start = max((i for i, l in enumerate(out) if l.startswith("ladder: run ") and "building gen" in l), default=None)
    if start is None:
        return None
    m = re.search(r"building gen(\d+)", out[start])
    g = int(m.group(1))
    stage = "self-play"
    for l in out[start:]:
        k = re.match(r"\[(1|1b|2|3|4|4b|5)(/5)?\]", l)
        if k:
            stage = {"1": "self-play", "1b": "self-play", "2": "train", "3": "export", "4": "arena",
                     "4b": "panel", "5": "publish"}[k.group(1)]
    w = d / "work" / f"gen{g:04d}"
    done, total, unit = 0, 1, ""
    if stage == "self-play":
        pr = snapshot.jload(d / "replay" / f"g{g - 1:04d}" / "progress.json") or {}
        done, total, unit = pr.get("games", 0), pr.get("target") or c.get("games", 1), "games"
    elif stage == "train":
        done, total, unit = jl_last(w / "loss.jsonl").get("step", 0), c.get("steps", 1), "steps"
    elif stage == "arena":
        mx = c.get("sprt_max_blocks", 400) if c.get("gate") == "sprt" else c.get("arena_blocks", 50)
        done, total, unit = lines(w / "arena-best.jsonl") // 4, mx, "blocks (SPRT may stop early)"
    elif stage == "panel":
        done, total, unit = lines(w / "panel.vs_random.jsonl") // 4, 2000, "blocks"
    done = min(done, total)
    frac = done / total if total else 0
    i = STAGES.index(stage)
    gen_frac = sum(STAGE_WEIGHT[s] for s in STAGES[:i]) + STAGE_WEIGHT[stage] * frac
    # Gen start and the mean length of finished generations, from supervisor.log.
    starts, ends = {}, {}
    try:
        for l in (d / "supervisor.log").read_text().splitlines():
            k = re.match(r"(\S+ \S+)\s+gen gen(\d+): (starting|done)", l)
            if k:
                t = time.mktime(time.strptime(k.group(1), "%Y-%m-%d %H:%M:%S"))
                (starts if k.group(3) == "starting" else ends)[int(k.group(2))] = t
    except OSError:
        pass
    durs = [ends[k] - starts[k] for k in ends if k in starts]
    mean_min = round(sum(durs) / len(durs) / 60, 1) if durs else None
    eta = None
    if g in starts:
        el = time.time() - starts[g]
        f = min(gen_frac, 1)
        if f >= 0.15:  # extrapolate this generation's own pace
            eta = time.strftime("%H:%M", time.localtime(starts[g] + el / f))
        elif mean_min:
            eta = time.strftime("%H:%M", time.localtime(starts[g] + max(mean_min * 60, el + 60)))
    gens = r["generations"]
    return {"run": r["name"], "alive": r["alive"], "building": f"gen{g}", "stage": stage,
            "stage_no": i + 1, "stages": len(STAGES), "stage_done": done, "stage_total": total, "unit": unit,
            "stage_pct": round(100 * frac, 1), "gen_pct": round(100 * min(gen_frac, 1), 1),
            "gens_done": len(gens), "accepted": sum(1 for x in gens if x.get("accepted")), "best": r.get("best"),
            "mean_gen_min": mean_min, "eta": eta,
            "started": time.strftime("%H:%M", time.localtime(starts[g])) if g in starts else None,
            "updated": time.strftime("%Y-%m-%d %H:%M:%S")}


# Fixed reference matches vs their net (2026-12-03, data.nosync/xarena/), so the
# per-generation rows have something to stand against.
XARENA_REFS = [
    ("greedy3", 16, 49.5, 96.2, 0.0),
    ("mcts:200:rollout,greedy3=0", 20, 60.2, 90.9, 0.0),
    ("mcts:2000:rollout,greedy3=0", 10, 75.4, 91.3, 0.1),
]


def branched_at(name: str) -> int:
    """A run made by tools/branch_run.sh carries its source's generations up to
    this one (BRANCH.json); they are shown once, under the source run."""
    b = snapshot.jload(snapshot.RUNS / name / "BRANCH.json") or {}
    return int(b.get("at_gen") or 0)


def xarena_rows(runs: list[dict], now: str) -> list[dict]:
    """One row per generation measured against their net (data/runs/RUN/xarena/),
    plus the fixed reference matches."""
    rows = [{"who": f"ref: {a}", "run": "", "gen": None, "accepted": None, "games": n, "our_points": us,
             "their_points": them, "margin": round(us - them, 1), "margin_ci95": None, "win_share": w,
             "win_ci95": None, "fallback_rate": None, "done": True, "updated": "2026-12-03"}
            for a, n, us, them, w in XARENA_REFS]
    for r in runs:
        d = snapshot.RUNS / r["name"] / "xarena"
        if not d.is_dir():
            continue
        acc = {g["gen"]: g.get("accepted") for g in r["generations"]}
        for f in sorted(d.glob("gen*.jsonl")):
            if f.name.endswith(".notes.jsonl"):
                continue
            g = int(f.stem[3:])
            if g <= branched_at(r["name"]):
                continue
            s = snapshot.jload(f.with_suffix(".summary.json"))
            if s:
                rows.append({"who": f"{r['name']} gen{g}", "run": r["name"], "gen": g, "accepted": acc.get(g),
                             "games": s["games"], "our_points": round(s["our_mean_score"], 1),
                             "their_points": round(s["their_mean_score"], 1),
                             "margin": round(s["our_margin"][0], 1), "margin_ci95": round(s["our_margin"][1] or 0, 1),
                             "win_share": round(s["our_win_share"][0], 3), "win_ci95": round(s["our_win_share"][1] or 0, 3),
                             "fallback_rate": round(s["fallback_rate"], 4), "done": True, "updated": now})
            else:
                n = lines(f)
                rows.append({"who": f"{r['name']} gen{g} (playing)", "run": r["name"], "gen": g, "accepted": acc.get(g),
                             "games": n, "our_points": None, "their_points": None, "margin": None, "margin_ci95": None,
                             "win_share": None, "win_ci95": None, "fallback_rate": None, "done": False, "updated": now})
    return rows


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
            if g["gen"] <= branched_at(r["name"]):
                continue
            runs.append({"run": r["name"], "alive": r["alive"], **{k: v for k, v in g.items() if k != "panel"}})
    progress = [p for r in snap["runs"] if r["alive"] for p in [run_progress(r)] if p]
    xarena = xarena_rows(snap["runs"], now)
    exps = [{k: e.get(k) for k in ("when", "id", "tier", "hypothesis", "flag", "baseline", "metric", "result", "ci",
                                     "threshold", "decision", "commit")} for e in snap["experiments"]]
    files = {
        "heuristics.json": {"rows": heur, "meta": [{"label": "Made by", "value": "tools/dashboard_export.py from data/experiments/log.jsonl"},
                                                    {"label": "Exported", "value": now}]},
        "references.json": {"rows": REFERENCES, "meta": [{"label": "Note", "value": "Fixed numbers from the deleted all4 run, 2026-12-01"}]},
        "bench.json": {"rows": bench, "meta": [{"label": "Exported", "value": now}, {"label": "Disk free", "value": f"{snap['disk_free_gb']} GB"}]},
        "runs.json": {"rows": runs, "meta": [{"label": "Exported", "value": now}]},
        "progress.json": {"rows": progress, "meta": [{"label": "Exported", "value": now},
                                                      {"label": "Overall bar", "value": "stage weights " + json.dumps(STAGE_WEIGHT)}]},
        "experiments.json": {"rows": exps, "meta": [{"label": "Exported", "value": now}]},
        "xarena.json": {"rows": xarena, "meta": [
            {"label": "Opponent", "value": "bmboucher/wingspan bundled 2-player net (greedy), our engine refereeing; tools/xbridge/README.md"},
            {"label": "Calibration", "value": "their net vs itself: 87.6 in our engine, 87.7 in theirs (200 games each)"},
            {"label": "Exported", "value": now}]},
    }
    for name, doc in files.items():
        (out / name).write_text(json.dumps(doc, indent=1))
    print(json.dumps({k: len(v["rows"]) for k, v in files.items()}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
