#!/usr/bin/env python3
"""Tier-2 arena experiment (IMPROVEMENT-PLAN.md §2): each arm's candidate
plays one seat against the same baseline on the same paired deals (fixed
seed), and the result is logged to the experiment log with its interval and
the threshold stated before the run.

    python3 tools/arena_exp.py --name I4-playout \\
        --baseline mcts:200:rollout \\
        --arm "greedy3-eqsims=mcts:200:rollout,greedy3=0" \\
        --arm "greedy3-eqtime=mcts:110:rollout,greedy3=0" \\
        --blocks 200 --seed 41 --threshold "utility>0" \\
        --hypothesis "Heuristic playouts make rollout search stronger" \\
        [--wait-for data/bench/d_roll_v1/DONE] [--threads 14]

Metrics per arm, from the candidate's seat in each 4-game block:
  utility   0.7 win share + 0.3 softmax(score/8) (the training objective; null 0.25)
  win share (null 0.25), centred score (candidate minus table mean, points)
Each reported as the mean over blocks with a 95% interval (1.96 SD/sqrt(blocks)).
Decision: "keep" when the threshold's metric clears it with the whole interval,
"drop" when the whole interval is on the wrong side, else "inconclusive".

--confirm-seed S (plan §2: re-run on a fresh seed before a final claim):
every arm decided "keep" is played again on deals seeded S into
LABEL.confirmS.jsonl; the final decision is "keep" only if that run's
utility mean is also > 0.25, else "not confirmed". Both runs get a row in the
experiment log (ids NAME-LABEL and NAME-LABEL-confirmS); LABEL.summary.json
carries decision_first_seed, confirm and the final decision. Without the
flag nothing changes.

Resumable: the arena appends games to its jsonl and skips games already there;
Ctrl-C stops between or inside arms without losing finished games.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import explog  # noqa: E402

STOP = {"n": 0}


def utility(scores: list[float], win: list[float], k: int, beta=0.3, temp=8.0) -> float:
    m = max(scores)
    ex = [math.exp((s - m) / temp) for s in scores]
    return (1 - beta) * win[k] + beta * ex[k] / sum(ex)


def summarize(path: Path) -> dict:
    blocks: dict[int, list[tuple[float, float, float]]] = {}
    for line in path.read_text().splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        k, sc, w = r["seat"], r["scores"], r["win"]
        u = utility(sc, w, k)
        centred = sc[k] - sum(sc) / len(sc)
        blocks.setdefault(r["block"], []).append((u, w[k], centred, sc[k]))
    full = [v for v in blocks.values() if len(v) == 4]
    out = {"blocks": len(full), "games": 4 * len(full)}
    if len(full) < 2:
        return out
    for i, name in enumerate(("utility", "win_share", "centred_score", "points")):
        xs = [sum(g[i] for g in v) / len(v) for v in full]
        mu = sum(xs) / len(xs)
        sd = math.sqrt(sum((x - mu) ** 2 for x in xs) / (len(xs) - 1))
        out[name] = round(mu, 4)
        out[name + "_ci95"] = round(1.96 * sd / math.sqrt(len(xs)), 4)
    return out


def decide(s: dict, threshold: str) -> str:
    # "utility>0.25", "centred_score>0", "win_share<0.25"
    for op in (">", "<"):
        if op in threshold:
            metric, val = threshold.split(op)
            metric, val = metric.strip(), float(val)
            if metric == "utility" and val == 0:
                val = 0.25  # "utility>0" means better than an equal player
            mu, ci = s.get(metric), s.get(metric + "_ci95")
            if mu is None:
                return "inconclusive"
            lo, hi = mu - ci, mu + ci
            good = lo > val if op == ">" else hi < val
            bad = hi < val if op == ">" else lo > val
            return "keep" if good else "drop" if bad else "inconclusive"
    raise SystemExit(f"bad --threshold {threshold!r}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--name", required=True)
    ap.add_argument("--baseline", required=True)
    ap.add_argument("--arm", action="append", required=True, help="LABEL=CANDIDATE_SPEC")
    ap.add_argument("--blocks", type=int, default=200)
    ap.add_argument("--seed", type=int, default=41)
    ap.add_argument("--threads", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--sets", default="all")
    ap.add_argument("--players", type=int, default=4)
    ap.add_argument("--threshold", default="utility>0")
    ap.add_argument("--hypothesis", default="")
    ap.add_argument("--tier", default="2")
    ap.add_argument("--wait-for", help="wait until this file exists before starting")
    ap.add_argument("--out", help="default data/experiments/arena/NAME")
    ap.add_argument("--confirm-seed", type=int, default=None,
                    help="rerun every arm decided keep on deals seeded S (LABEL.confirmS.jsonl); final keep "
                         "only if that utility mean is also > 0.25, else 'not confirmed'")
    ap.add_argument("--arena", default=None, help="arena binary (default target/release/arena)")
    a = ap.parse_args()
    signal.signal(signal.SIGINT, lambda *_: STOP.__setitem__("n", STOP["n"] + 1))

    out = Path(a.out) if a.out else ROOT / "data" / "experiments" / "arena" / a.name
    out.mkdir(parents=True, exist_ok=True)
    if a.wait_for:
        w = Path(a.wait_for) if Path(a.wait_for).is_absolute() else ROOT / a.wait_for
        while not w.exists():
            if STOP["n"]:
                return 130
            time.sleep(60)
    arena = Path(a.arena) if a.arena else ROOT / "target" / "release" / "arena"
    metric = a.threshold.replace(">", " ").replace("<", " ").split()[0]

    def play(label: str, spec: str, seed: int, stem: str):
        """One arena into OUT/STEM.jsonl; its summary, or an exit code."""
        f = out / f"{stem}.jsonl"
        cmd = [str(arena), "--candidate", spec, "--baseline", a.baseline, "--blocks", str(a.blocks), "--seed", str(seed),
               "--threads", str(a.threads), "--sets", a.sets, "--players", str(a.players), "--out", str(f)]
        print(f"[{a.name}] {stem}: {' '.join(cmd)}", flush=True)
        t0 = time.time()
        p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=open(out / f"{stem}.log", "a"),
                             start_new_session=True)
        while p.poll() is None:
            if STOP["n"]:
                p.send_signal(signal.SIGINT)
                p.wait()
                print(f"[{a.name}] stopped; rerun to resume", flush=True)
                return 130
            time.sleep(2)
        s = summarize(f)
        s.update({"label": label, "candidate": spec, "baseline": a.baseline, "seed": seed, "seconds": round(time.time() - t0)})
        if s["blocks"] < a.blocks:
            print(f"[{a.name}] {stem}: only {s['blocks']}/{a.blocks} blocks complete (exit {p.returncode}); rerun to resume")
            return 1
        return s

    def log_row(stem_id: str, spec: str, s: dict, decision: str, extra: dict, marker: Path):
        if marker.exists():
            return
        row = {"id": stem_id, "tier": a.tier, "hypothesis": a.hypothesis, "flag": spec,
               "baseline": a.baseline, "metric": metric, "result": s.get(metric), "ci": s.get(metric + "_ci95"),
               "n": s["blocks"], "threshold": a.threshold, "decision": decision, **extra,
               "summary": s, "when": time.strftime("%Y-%m-%d %H:%M:%S"), **explog.provenance()}
        explog.append(row)
        marker.write_text("ok\n")

    def show(stem: str, s: dict, decision: str):
        print(f"[{a.name}] {stem}: utility {s.get('utility')} ± {s.get('utility_ci95')}, win {s.get('win_share')} ± "
              f"{s.get('win_share_ci95')}, centred {s.get('centred_score')} ± {s.get('centred_score_ci95')} -> {decision}",
              flush=True)

    results = {}
    for arm in a.arm:
        label, spec = arm.split("=", 1)
        s = play(label, spec, a.seed, label)
        if isinstance(s, int):
            return s
        s["decision"] = decide(s, a.threshold)
        if a.confirm_seed is None or s["decision"] != "keep":
            results[label] = s
            (out / f"{label}.summary.json").write_text(json.dumps(s, indent=1))
            log_row(f"{a.name}-{label}", spec, s, s["decision"], {}, out / f"{label}.logged")
            show(label, s, s["decision"])
            continue
        # --confirm-seed: a "keep" on the fixed deals is rerun on fresh deals; the
        # final decision is "keep" only if the confirmation's utility mean is also
        # > 0.25 (an equal player's), else "not confirmed". Both are logged.
        log_row(f"{a.name}-{label}", spec, s, s["decision"],
                {"note": f"first seed; confirmation on seed {a.confirm_seed} follows"}, out / f"{label}.logged")
        show(label, s, s["decision"] + f" (confirming on seed {a.confirm_seed})")
        stem = f"{label}.confirm{a.confirm_seed}"
        c = play(label, spec, a.confirm_seed, stem)
        if isinstance(c, int):
            return c
        c["decision_on_its_own"] = decide(c, a.threshold)
        confirmed = c.get("utility") is not None and c["utility"] > 0.25
        final = "keep" if confirmed else "not confirmed"
        (out / f"{stem}.summary.json").write_text(json.dumps(c, indent=1))
        log_row(f"{a.name}-{label}-confirm{a.confirm_seed}", spec, c, final,
                {"rule": "keep iff the first seed keeps and the confirmation's utility mean > 0.25",
                 "first_seed": a.seed, "first_decision": s["decision"], "first_utility": s.get("utility")},
                out / f"{stem}.logged")
        show(stem, c, final)
        s.update({"decision_first_seed": s["decision"], "confirm": c, "decision": final})
        results[label] = s
        (out / f"{label}.summary.json").write_text(json.dumps(s, indent=1))
    (out / "summary.json").write_text(json.dumps(results, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
