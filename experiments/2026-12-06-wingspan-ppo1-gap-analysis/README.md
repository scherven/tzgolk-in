---
id: 2026-12-06-wingspan-ppo1-gap-analysis
title: Where ppo1 (i1700) loses its last 6 points: handover by decision group and by round
area: wingspan
kind: analysis
status: done
started: 2026-12-06 ~10:00
ended: 2026-12-06 11:21
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-handover-r1-ablation, 2026-12-05-wingspan-ppo1-baseline, 2026-12-06-wingspan-ppo1-anneal-final]
---

<!-- wingspan-backfill -->

## Question

Question 4 of the overnight report, chosen by the user ("1 4 5", 2026-12-06 11:06 local): does ppo1's remaining gap to their net sit in one decision type or one stage, which would point to an encoding hole?

## Setup

- `data.nosync/experiments/ppo1-gap/run.sh`, `analyse.py` (copied to `code/`): `xarena --handover theirs:R [--handover-frames GROUP]`, ppo1 i1700 raw policy, 300 pairs (600 games) per arm, paired deals.

## Decision rule

Logged threshold: one group ≥ half the gap.

## Results

- **`ppo1-gap-analysis`** (logged 2026-12-06 11:21:49): hypothesis: ppo1's remaining gap to their net sits in one decision type or one stage (which would point to an encoding gap). Flag/setup: `xarena --handover theirs:R [--handover-frames GROUP], ppo1 i1700 policy, 300 pairs per arm, paired deals`. Baseline: ppo1 i1700 all game: -6.2 ± 1.2. Metric: paired margin gain when their net plays one group of our decisions. Result: **all +6.3; setup +0.0; action +0.1; play +0.4; gather +2.2 (eggs +0.6, powers +0.8); by round cumulative r1 +1.5, r1-2 +3.0, r1-3 +4.6 (~1.5 per round)** ± 1.2. Threshold: one group >= half the gap. Decision: **measured**. Note: No single group: the groups sum to +2.7 of +6.3, so most of the gap is in how decisions fit together; it is spread evenly over the four rounds. No sign of a localised encoding hole.

| their net plays | margin | gain over ppo1 alone |
|---|---|---|
| nothing | −6.2 ± 1.2 | — |
| everything | 0.0 | +6.3 ± 1.3 |
| setup | −6.2 | +0.0 ± 1.1 |
| action choice | −6.2 | +0.1 ± 1.3 |
| bird play | −5.8 | +0.4 ± 0.8 |
| gathering | −4.0 | +2.2 ± 1.1 |
| egg placement only | −5.7 | +0.6 ± 0.7 |
| powers and brown offers only | −5.4 | +0.8 ± 0.8 |
| round 1 | −4.8 | +1.5 ± 1.3 |
| rounds 1–2 | −3.2 | +3.0 ± 1.3 |
| rounds 1–3 | −1.6 | +4.6 ± 1.3 |

## Verdict

No single group: the groups sum to +2.7 of +6.3, so most of the gap lies in how decisions fit together. It is spread evenly (~1.5 points per round); gathering is the largest single piece (+2.2). There is no sign of a localised encoding hole, so the answer was more training, not an input fix.

## Next

Motivated the lr anneal (`2026-12-06-wingspan-ppo1-anneal-final`), whose final gap analysis found rounds 1–2 level.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `ppo1-gap-analysis`; `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`) (addendum); `wingspan/data.nosync/experiments/ppo1-gap/`. Certain.

