---
id: 2026-12-11-brass-league-vs-cont
title: 4p-league (PFSP opponent pool) vs 4p-cont (plain continuation) from 4p-b i2603
area: brass
kind: run
status: done
started: 2026-12-11 00:32
ended: 2026-12-11 08:34
machine: mac
asked_by: user
recorded: reconstructed (run folders, bench/after.*, LEAGUE.md, transcript d34fba56)
related: [2026-12-10-brass-exploiters, 2026-12-10-brass-4p-styles, 2026-12-14-brass-4p-cont-continuation]
---

## Question
Does training against a quality-sampled pool of diverse opponents (league, E2 in LEAGUE.md) beat plain self-play continuation? The user, after the exploiter result: "try some other stuff, you have about 8.5 hours."

## Setup
- Code: `d17e2b8` (`selfplay/train/league.py`, PFSP), `ab0b6b6` (`brass/ai/campaigns/league-run.json`, `league-4p.json`, `brass/tools/bench_after.py`).
- Both from `inits/4p-b-i2603.state.pt`, 1,000 games/iteration, 6 threads, residual, eval every 25 vs i2603 (200 deals). 4p-league adds `--league league-4p.json --league-prob 0.4 --explore-prob 0.05`. Pool: 4p-a i2720, 4p-lead i2070, 4p-b i1600, 4p-b no-scout, 4p-b Pottery ×50/develop ×4, exploiter x-i2392 i510, four style slots of 4p-styles i2530, own past nets; PFSP weighting, σ 10.
- 8 h side by side (league 1,143 iterations, cont 1,110), then `bench_after.py`: each newest net 1 vs 3 against i2603 both ways and vs 4p-a, 500 deals.

## Decision rule
None written beyond "compare with the control".

## Results
| Run (iterations) | alone vs 3 × i2603 | i2603 alone vs 3 × run | alone vs 3 × 4p-a |
|---|---|---|---|
| 4p-league (1140) | +0.78 ± 0.42 | −1.73 | +1.44 ± 0.53 |
| 4p-cont (1110) | +1.28 ± 0.42 | −1.57 | +0.30 ± 0.56 |

- Eval curves vs i2603 track each other (~+1 by i1100).
- League stats (`results/league_stats.json`): main net's EMA win share ~0.43–0.58 against every entry; no cycle found.
- Same bench: 4p-styles (3375 it.) +1.70 / −4.69 / +3.50; 4p-search80 −10.31 / +8.82 / −7.58. `results/after.log`, `results/after.jsonl`, `results/eval_summary.txt`.

## Verdict
No clear difference between league and plain continuation; the league's edge vs 4p-a is barely outside noise and it is behind vs i2603. 4p-b was still improving slowly under plain PPO (~+1–2 VP per 1,000 iterations).

## Next
League dropped; 4p-cont became the main line ([2026-12-13-brass-cont-long-vs-styles], [2026-12-14-brass-4p-cont-continuation]).

## Sources
`brass/data.nosync/runs/4p-league`, `4p-cont` (eval up to i1110), `brass-league.log`, `brass/data.nosync/bench/after.*`; `selfplay/LEAGUE.md`; transcript d34fba56 06:27Z, 14:34Z Dec 11. High confidence.
