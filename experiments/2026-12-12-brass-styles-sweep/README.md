---
id: 2026-12-12-brass-styles-sweep
title: Style share sweep (0%, 10%, 30%, 60%) at equal training
area: brass
kind: run
status: done
started: 2026-12-12 14:35
ended: 2026-12-12 23:48
machine: mac
asked_by: user
recorded: reconstructed (run folders, bench/run_curve.jsonl, LEAGUE.md, transcript d34fba56)
related: [2026-12-10-brass-4p-styles, 2026-12-13-brass-cont-long-vs-styles]
---

## Question
The user: "can we try tuning the 30%? e.g. trying different numbers." Does the share of games with a style seat matter at equal training?

## Setup
- Code: `4039e7b` (`brass/ai/campaigns/styles-sweep.json`, `brass/tools/run_curve.py`).
- 4p-styles10 (10%) and 4p-styles60 (60%), 1,112 iterations each from i2603, side by side (4 h 20 min), otherwise as 4p-styles. Compared with 4p-cont (0%) and 4p-styles (30%) at the same iterations.
- run_curve: 1 seat, 4,000 deals per checkpoint (± 0.15 / 0.19), mean of i900, 950, 1000, 1030, 1060, 1090, 1110. Command in `code/session_commands.sh`.

## Decision rule
Set 19:40Z Dec 12, before results: compare the seven-checkpoint means; a difference under 0.5 VP, or one that shows against only one opponent, counts as no effect.

## Results
| Share | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|
| 0% (4p-cont) | +1.24 | +0.42 |
| 10% | +0.99 | +0.27 |
| 30% (4p-styles) | +1.03 | +0.50 |
| 60% | +1.01 | +0.08 |

`results/run_curve.jsonl` (all run_curve rows), `results/eval_summary.txt`.

## Verdict
Every gap is under 0.5 VP: the share has no visible effect; 0% is slightly ahead vs i2603. One run per setting, so only large effects would show.

## Next
Run 0% as long as 4p-styles to see whether styles help over a long run ([2026-12-13-brass-cont-long-vs-styles]). Don't tune the style share again.

## Sources
`brass/data.nosync/runs/4p-styles10`, `4p-styles60`, `brass-styles-sweep.log`, `bench/run_curve.jsonl`; `selfplay/LEAGUE.md`; transcript d34fba56 19:40Z Dec 12, 04:48Z Dec 13. High confidence.
