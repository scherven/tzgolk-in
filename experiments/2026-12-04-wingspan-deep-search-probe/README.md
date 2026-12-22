---
id: 2026-12-04-wingspan-deep-search-probe
title: Deep-search / counterfactual probe on c3a gen 13: would deeper search or their move help?
area: wingspan
kind: probe
status: done
started: 2026-12-04 ~17:10
ended: 2026-12-04 17:31
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-c3-exploration-runs, 2026-12-04-wingspan-handwritten-plans]
---

<!-- wingspan-backfill -->

## Question

At decisions where we differ from their net, does deeper search move toward their choice, and does playing their move gain us points? (User: "Yes, run the probe", 2026-12-04 17:09 local.) It decides between a search problem and a strategy problem.

## Setup

- `xarena --probe` on c3a gen 13, seed 23, 60 games, 186 probes: deep search at 2,000 sims; 8 paired counterfactual finishes by our agent per branch (ours vs theirs). Analysis `data.nosync/experiments/c3a-probe/analyse.py` (copied to `code/`).

## Decision rule

none set.

## Results

- **`c3a-probe-deep-cf`** (logged 2026-12-04 17:31:00): hypothesis: At their decisions where we differ, deeper search or playing their move would gain points for us. Flag/setup: `xarena --probe on c3a gen13 (seed 23, 60 games, 186 probes): deep search 2000 sims; 8 paired counterfactual finishes by our agent per branch`. Baseline: our shallow (200-sim) choice. Metric: deep search picks theirs; mover's margin gain if their step. Result: **0.08** ± 0.55. Threshold: none. Decision: **measured**. Note: deep search keeps ours 71%, switches to theirs 21%, their visit share 0.27->0.28: more search does not move toward their style. Single-step gain if theirs +0.08+-0.55 pts overall (EggBonus +1.3+-1.1, eggs->food action -1.1+-1.0). Gap is not in isolated decisions but a whole strategy whose payoff needs consistent follow-up; single-move exploration (explore_eps) may be weak, sustained style perturbation or a different start more promising

Per decision kind: `results/summary.txt`.

## Verdict

Not a search problem: deep search keeps our choice 71% of the time, and their visit share barely moves (0.27→0.28). Swapping in their single move gains +0.08 ± 0.55 points overall. The gap is a whole strategy whose payoff needs consistent follow-up, not isolated decisions.

## Next

Pointed away from single-move exploration (`explore_eps`) toward sustained style changes (plans: `2026-12-04-wingspan-handwritten-plans`, c3e). Retrospective: the deep-search probe and the plans test both pointed at the value signal.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `c3a-probe-deep-cf`; `wingspan/data.nosync/experiments/c3a-probe/`. Certain.

