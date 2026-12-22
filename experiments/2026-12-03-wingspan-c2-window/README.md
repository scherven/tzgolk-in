---
id: 2026-12-03-wingspan-c2-window
title: Training window: newest 20k / 40k games vs all of c2c's history
area: wingspan
kind: test
status: done
started: 2026-12-03 ~17:00
ended: 2026-12-03 17:43
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-c2-ladder-runs]
---

<!-- wingspan-backfill -->

## Question

One of the two changes the user approved for c2d ("try both of those then", 2026-12-03 17:01): does training on all of c2c's history beat the newest 40k games?

## Setup

- `data.nosync/experiments/c2-window/run.sh` (copied to `code/`): w256b6, value_q 0.5, from scratch, 30k steps on c2c g0000–g0012, window_games 20000 / 40000 / 1000000 (all, 5.58M records); held-out value CE on g0013; arena vs c2c gen 14 (mix 0.5, 200 sims, 200 games).

## Decision rule

none written down; keep the all-history window if not worse.

## Results

- **`c2-window-all`** (logged 2026-12-03 17:43:59): hypothesis: Training on all of c2c's history beats the newest 40k games. Flag/setup: `window_games 20000 / 40000 / all (5.58M records), w256b6 q50 from scratch 30k steps on c2c g0000-g0012`. Baseline: window_games 40000. Metric: held-out value CE on g0013; win share vs c2c gen14 (mix0.5, 200 sims, 200 games). Result: **0.51** ± 0.067. Threshold: none. Decision: **keep: all-history window (small value-CE gain, arena within noise); used in c2d**. Note: value CE 20k 0.5511 / 40k 0.5454 / all 0.5440; arena vs gen14 0.48 / 0.48 / 0.51 +-0.07; best steps 9.5k / 25.9k / 26.3k; from-scratch nets match the warm-started gen14

`results/run.log` and `results/ref.txt` hold the raw output.

## Verdict

Kept: all-history gave a slightly lower value CE (0.5440 vs 0.5454 for 40k, 0.5511 for 20k); arena results 0.48 / 0.48 / 0.51 ± 0.07, all within noise. Nets trained from scratch matched the warm-started gen 14.

## Next

Used in c2d (window all, 12k games). It did not break the plateau.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `c2-window-all`; `wingspan/data.nosync/experiments/c2-window/`. Certain.

