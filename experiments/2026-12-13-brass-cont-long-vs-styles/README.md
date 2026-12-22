---
id: 2026-12-13-brass-cont-long-vs-styles
title: Long run, plain PPO (4p-cont) to i3377 vs 4p-styles at equal length
area: brass
kind: run
status: done
started: 2026-12-13 08:30
ended: 2026-12-13 17:40
machine: mac
asked_by: user
recorded: reconstructed (run folder 4p-cont, bench/run_curve.jsonl, LEAGUE.md, transcript d34fba56)
related: [2026-12-12-brass-styles-sweep, 2026-12-10-brass-4p-styles, 2026-12-14-brass-4p-cont-continuation]
---

## Question
4p-styles was the strongest net but trained 3× longer than 4p-cont. Do styles help over a long run? The user: "Yes, run it" (continue the 0% run from i1114 to the same 3,375 iterations).

## Setup
- Code: `0585a2a` (`brass/ai/campaigns/cont-long.json`, ppo.py raises the open-file limit after the first launch crash-looped). Same settings as 4p-cont (from i2603, 1,000 games, residual, 6 threads).
- A first attempt on the night of Dec 12 never launched (interrupted); ran 08:30–17:02 Dec 13 (~15 s/iteration).
- Comparison by `brass/tools/run_curve.py`, 4,000 deals per checkpoint; head-to-heads by inline arena calls (`code/session_commands.sh`).

## Decision rule
Set before: compare means of i3200, 3230, 3260, 3290, 3320, 3350, 3370; a gap under 0.5 VP, or against only one opponent, counts as no effect. If 0% catches up, drop styles.

## Results
| Mean of 7 checkpoints | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|
| 0% (4p-cont) | +1.32 | +3.06 |
| 30% (4p-styles) | +1.72 | +3.11 |

- The +0.40 vs i2603 shows at all seven checkpoints, but at i1500–3000 0% was ahead by 0.06–0.20.
- Head to head at i3370: 4p-cont alone vs 3 × 4p-styles −0.41 ± 0.15; 4p-styles alone vs 3 × 4p-cont −0.71 ± 0.16.
- 4p-cont i3370 alone vs 3 × earlier self / reverse (± 0.16): i1110 +0.46 / −3.01; i2000 +0.05 / −1.83; i2700 +0.37 / −1.61; i3000 +0.46 / −0.94.
- vs i2603 both runs flat since ~i2000 (+1.1 to +2.0); vs 4p-a both still rising.
- `results/run_curve.jsonl`, `results/session_outputs.txt`.

## Verdict
Both gaps are under the rule's 0.5 VP: styles add nothing measurable; 4p-styles' earlier lead was its longer training. Recommendation (taken): drop styles and continue plain PPO.

## Next
4p-cont continued overnight and beyond ([2026-12-14-brass-4p-cont-continuation]).

## Sources
`brass/data.nosync/runs/4p-cont`, `brass-cont-long.log`, `bench/run_curve.jsonl`; `selfplay/LEAGUE.md` "Long run"; transcript d34fba56 13:30Z, 22:27–22:41Z Dec 13. High confidence.
