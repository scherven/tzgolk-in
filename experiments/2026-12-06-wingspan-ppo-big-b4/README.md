---
id: 2026-12-06-wingspan-ppo-big-b4
title: PPO variants overnight: a 512×8 net (ppo-big) and 4,000 games per iteration (ppo-b4)
area: wingspan
kind: run
status: stopped
started: 2026-12-06 02:10
ended: 2026-12-06 11:08
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-ppo1-baseline, 2026-12-06-wingspan-ppo4-run]
---

<!-- wingspan-backfill -->

## Question

Is net size what limits the PPO policy? Is a bigger batch per update (4,000 games, the same gradient steps per game) better per game? Overnight experiments for the 9 am discussion ("aim for everything to be wrapped up tomorrow at 9 am so we can discuss", 2026-12-05 23:13 local).

## Setup

- ppo-big: `--width 512 --blocks 8`, 6 threads. ppo-b4: `--games 4000`, 6 threads. Otherwise ppo1's config, from scratch (`runs/ppo-big`, `runs/ppo-b4`).
- Morning eval: `data.nosync/experiments/overnight/final_eval.sh` (copied to `code/`) at 07:30, the latest net of every ppo* run, raw policy vs their net, 200 pairs (400 games).

## Decision rule

Logged threshold: +2 points over ppo1 at equal games.

## Results

- **`ppo-big-b4-overnight`** (logged 2026-12-06 07:36:22): hypothesis: A bigger net (512x8) or 4000 games per iteration learns faster per game than ppo1. Flag/setup: `train/ppo.py --width 512 --blocks 8 (ppo-big); --games 4000 (ppo-b4)`. Baseline: ppo1 at equal games. Metric: eval margin vs bmboucher net at equal games; morning 400-game eval. Result: **ppo-big 380k games -15.9±1.2 (ppo1 at 375k -15.5); ppo-b4 770k games -12.7±1.1 (ppo1 ~-11 at 750k); ppo1 i1473 -7.2±1.2, win 0.32** ± 1.2. Threshold: +2 pt over ppo1 at equal games. Decision: **measured**. Note: No gain from size so far; 4x batch slightly worse per game. Runs left running for the 9 am decision. Report: reports/Overnight PPO results 2026-12-06.md

By games trained (100-game evals, from `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`)):

| games trained | ppo1 | ppo-e03 | ppo-e05 | ppo-big | ppo-b4 |
|---|---|---|---|---|---|
| 0–200k | −32.0 | −30.5 | −32.3 | −27.8 | −31.9 |
| 200–400k | −16.9 | −18.2 | −18.4 | −19.0 | −19.2 |
| 400–600k | −12.5 | −13.3 | −14.3 | — | −16.9 |
| 600–800k | −11.1 | −12.1 | −11.8 | — | −13.5 |

Morning eval (400 games): ppo1 i1473 −7.2 ± 1.2; ppo-b4 i192 −12.7 ± 1.1; ppo-big i380 −15.9 ± 1.2.

## Verdict

No gain from size so far (level with ppo1 at equal games, 1.5× slower per iteration). 4,000 games per iteration is 1.5–4 points behind per game: fresher data per update matters more than larger batches.

## Next

Both stopped 11:08 (ppo-big i603, ppo-b4 i301) by the user's 9 am decision. ppo4 later used a 512×8 net anyway for long-run accuracy ("make it as big as you think is reasonable", `2026-12-06-wingspan-ppo4-run`). Report: `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`).

## Sources

- `wingspan/data.nosync/runs/{ppo-big,ppo-b4}/`, `data.nosync/experiments/overnight/` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`ppo-big-b4-overnight`); `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`).

