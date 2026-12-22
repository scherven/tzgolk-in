---
id: 2026-12-11-brass-distill-probe64
title: Offline distillation with 64-sim targets, 400 vs 1800 games (distill_probe)
area: brass
kind: probe
status: done
started: 2026-12-11 23:21
ended: 2026-12-12 00:41
machine: mac
asked_by: user
recorded: reconstructed (bench/distill-probe64, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-search-repeat, 2026-12-12-brass-4p-expert]
---

## Question
With cleaner (64-sim) targets and more games, does a gentle offline update make i2603 copy the search's departures on new games and gain strength? Is noise or data size the limit? The user: "Yes, run it."

## Setup
- Code: `09b0413` (`brass/tools/distill_probe.py`: 64-sim targets, learning-curve runs, held-out departures).
- 2,000 searched games (67 min of search) in chunks `c200-00…09`; last 200 held out (2,107 confident departures). KL to the start net on unsearched and unconfident rows, 3 epochs. Nets: s400 (400 games, lr 1e-4), s1800, s1800-fast (lr 3e-4), self1800 (control on own moves). Arena 4,000 deals each.

## Decision rule
Stated: success = the net picks up the search's departures on held-out games and gains vs 4p-a. If it still learns nothing, drop distillation.

## Results
| Net | plays the search's departure (held out) | leaves a move the search agreed with | vs 3 × 4p-a | vs 3 × i2603 |
|---|---|---|---|---|
| i2603 | 0% | 0% | −0.47 ± 0.20 | 0 |
| s400 | 5.9% | 0.7% | −0.38 ± 0.19 | +0.23 ± 0.11 |
| s1800 | 7.6% | 0.8% | −0.32 ± 0.20 | +0.25 ± 0.11 |
| s1800-fast | 9.4% | 1.2% | −0.36 ± 0.20 | +0.25 ± 0.12 |
| self1800 | 4.3% | 0.7% | −0.54 ± 0.20 | −0.04 ± 0.10 |

Arena files in `results/`.

## Verdict
First search training that helped at all: a small real gain (+0.25 vs i2603) over the control, but 4.5× the games added nothing measurable, and the gain vs 4p-a is within noise. One 400-game round costs ~14 min of search vs ~+0.04 VP from plain PPO in that time, so repetition looked worth one overnight test.

## Next
Expert iteration in repeated gentle rounds ([2026-12-12-brass-4p-expert]).

## Sources
`brass/data.nosync/bench/distill-probe64/` (nets and arena jsons); `selfplay/LEAGUE.md`; transcript d34fba56 04:21Z, 05:31Z Dec 12. High confidence.
