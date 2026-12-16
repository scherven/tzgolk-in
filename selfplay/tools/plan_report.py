#!/usr/bin/env python3
"""How a forced-plan run (`ppo.py --plan`) is doing, from its log.jsonl.

    plan_report.py RUN_DIR [--group build_cotton] [--every 10]

Per iteration:
- plan margin: the planned seat's final margin over the others (is the net
  learning to make the plan work?);
- free share: the share of turn-level actions in GROUP that the policy chose
  itself, i.e. the group's share minus the forced moves (does the net now
  pick the plan's moves without being made to?). This assumes every forced
  move is in GROUP, which holds when GROUP is the plan's own action group.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--group", default="build_cotton")
    ap.add_argument("--every", type=int, default=10)
    a = ap.parse_args()
    rows = [json.loads(l) for l in (Path(a.run) / "log.jsonl").read_text().splitlines() if l.strip()]
    rows = [r for r in rows if "plan_margin" in r]
    if not rows:
        raise SystemExit("no plan rows in this run's log")
    print(f"{'iter':>5s} {'score':>6s} {'plan margin':>11s} {'forced/main':>11s} {a.group + ' total':>18s} {'free':>8s}")
    for i in range(0, len(rows), a.every):
        chunk = rows[i:i + a.every]
        n = len(chunk)
        mean = lambda f: sum(f(r) for r in chunk) / n
        forced = mean(lambda r: r["plan_forced"] / max(1, r["main_decisions"]))
        total = mean(lambda r: r["groups"].get(a.group, 0.0))
        print(f"{chunk[-1]['iter']:5d} {mean(lambda r: r['mean_score']):6.1f} {mean(lambda r: r['plan_margin']):+11.1f} "
              f"{forced:11.2%} {total:18.2%} {total - forced:+8.2%}")


if __name__ == "__main__":
    main()
