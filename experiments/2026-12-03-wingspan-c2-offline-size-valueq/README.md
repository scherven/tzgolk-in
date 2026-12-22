---
id: 2026-12-03-wingspan-c2-offline-size-valueq
title: Offline sweep on c2b replay: net size, value_q (root-value target blend) and mix 0
area: wingspan
kind: test
status: done
started: 2026-12-03 ~14:35
ended: 2026-12-03 15:21
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-c2-ladder-runs, 2026-12-01-wingspan-tier1-i3-small-net, 2026-12-01-wingspan-leaf-mix]
---

<!-- wingspan-backfill -->

## Question

Before branching c2c ("try a bigger net now, along with other improvements", 2026-12-03 14:33): does a bigger net learn 2p core self-play better, does blending the search root value into the value target (`--value-q 0.5`) cut value overfitting, and with value_q nets can search drop the playout blend (mix 0) at equal time?

## Setup

- Code: `tools/size_sweep.sh`, `tools/sweep_arena.sh` (committed `0858d41`), `train/train.py --value-q` (new that day).
- Data: c2b replay g0000–g0006, test on g0007. From scratch, 20k steps; sizes w128b3 / w256b6 / w512b6, outcome target vs value_q 0.5.
- Arenas: each net with mix 0.5 vs c2b gen 7 (mix 0.5); value alone (mix 0) vs gen 7 at mix 0; mix 0 at equal time (500 sims w128 / 250 sims w256) vs gen 7 at mix 0.5 with 200 sims. ±0.07 CIs (~200 games).

## Decision rule

none written down beyond "keep if better on test value CE and not worse in the arena".

## Results

- **`c2-size-w256b6`** (logged 2026-12-03 15:21:57): hypothesis: Bigger net (outcome value target) learns 2p core self-play better. Flag/setup: `--width 256 --blocks 6`. Baseline: —. Metric: test value_ce on c2b g0007 (w128b3 0.5749). Result: **0.58**. Threshold: none. Decision: **no gain alone**. Note: w512b6 0.5905; policy CE 1.0200/1.0192/1.0184; vs c2b gen7 mix0.5: 0.545/0.578/0.533 (+-0.07). From scratch, 20k steps on c2b g0000-g0006
- **`c2-value-q50`** (logged 2026-12-03 15:21:57): hypothesis: Value target = 0.5 outcome + 0.5 search root value cuts value overfitting. Flag/setup: `--value-q 0.5`. Baseline: —. Metric: test value_ce on c2b g0007 (outcome target 0.5749 at w128b3). Result: **0.5688**. Threshold: none. Decision: **keep**. Note: w256b6 0.5707 (outcome 0.5800), w512b6 0.5718 (0.5905); best step ~11k vs 5k; net value alone (mix0 vs gen7 mix0): 0.61/0.63/0.64 +-0.06 vs 0.48/0.50/0.51
- **`c2-mix0-eqtime`** (logged 2026-12-03 15:21:57): hypothesis: With value-q nets, dropping the playout blend wins at equal time. Flag/setup: `mix=0 (500 sims w128 / 250 sims w256 vs gen7 mix0.5 200)`. Baseline: —. Metric: win share vs c2b gen7 mix0.5. Result: **0.42**. Threshold: none. Decision: **reject; keep mix=0.5**. Note: q128 0.425+-0.07, q256 0.41+-0.07; same net mix0 vs mix0.5 equal sims 0.37

Summary:

| net | value CE, outcome target | value CE, value_q 0.5 | arena vs c2b gen 7 (mix 0.5) | value alone (mix 0) vs gen 7 mix 0 |
|---|---|---|---|---|
| w128b3 | 0.5749 | 0.5688 | 0.545 | 0.48 → 0.61 with value_q |
| w256b6 | 0.5800 | 0.5707 | 0.578 | 0.50 → 0.63 |
| w512b6 | 0.5905 | 0.5718 | 0.533 | 0.51 → 0.64 |

## Verdict

value_q 0.5 kept: better value CE at every size and much stronger value-only play (0.61–0.64 vs ~0.5). Size alone gave no gain (bigger overfits the value) but was adopted together with value_q for c2c (w256b6). mix 0 rejected again (0.41–0.43 at equal time).

## Next

c2c = w256b6 + value_q 0.5 (`2026-12-03-wingspan-c2-ladder-runs`). value_q was dropped in c4a together with the target change (`2026-12-05-wingspan-c4a-margin-target-run`); the retrospective lists re-adding it in margin space as open. The retrospective calls this offline sweep "the cheapest A/B we have".

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `c2-size-w256b6`, `c2-value-q50`, `c2-mix0-eqtime`. Certain.
- `wingspan/data.nosync/experiments/{c2-size,c2-size-q50}/`; memory `xbridge-external-ai.md` (2026-12-03 15:22).

