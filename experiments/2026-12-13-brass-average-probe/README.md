---
id: 2026-12-13-brass-average-probe
title: Is label noise what blocks learning from search? Averaged vs single searches (average_probe)
area: brass
kind: probe
status: done
started: 2026-12-13 23:38
ended: 2026-12-14 04:47
machine: mac
asked_by: user
recorded: reconstructed (bench/average-probe, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-distill-probe64, 2026-12-12-brass-4p-expert, 2026-12-14-brass-4p-cont-continuation]
---

## Question
The user: "why does search work during play but not training with evidence", then "how many games could we get in 24 hours". Before spending 24 h on searched games: if targets are averaged over several searches (less noise), does the net copy far more of them on new games and gain strength?

## Setup
- Code: `b7d3e30` (`brass/tools/average_probe.py`; a later fix to its wait check is in the same file's history).
- 2,000 games of i2603 self-play, 20% of turn decisions searched 8 times each at 64 sims; last 500 games held out. Nets: `self` (control, own moves), `once` (one search), `avg-same` (mean of 8 on the same rows; differs from `once` only in label noise), `avg`, `soft1`, `soft8`. Arenas 4,000 deals vs 3 × i2603 and vs 3 × 4p-a.

## Decision rule
Set before running: noise is the main problem if a net trained on averages (a) copies held-out changes at least twice as often as its single-search twin, each counted above `self`, and (b) gains at least +0.5 vs 3 × i2603. Then a 24 h run with averaged targets; otherwise ordinary training.

## Results
| Net | Copies, held out | Copies, training | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|---|---|
| start | 0 | 0 | 0 | −0.47 ± 0.20 |
| self | 4.1% | 6.0% | −0.02 ± 0.09 | −0.59 ± 0.20 |
| once | 5.0% | 16.6% | +0.04 ± 0.09 | −0.47 ± 0.19 |
| avg-same | 4.5% | 16.6% | +0.09 ± 0.09 | −0.45 ± 0.19 |
| avg | 4.5% | 21.6% | +0.05 ± 0.09 | −0.47 ± 0.19 |
| soft1 | 5.4% | 16.7% | +0.06 ± 0.10 | −0.53 ± 0.20 |
| soft8 | 5.9% | 17.2% | +0.08 ± 0.09 | −0.51 ± 0.20 |

Averaging cleans the targets (two single searches agree on 56% of confident departures; two means of 4 agree on 90%). `results/results.json`, `results/average-probe.log`.

## Verdict
Both parts of the rule fail: noise is not the main block at this data size (1,500 training games). The nets copy the search only on positions they trained on. No 24 h averaged-target run.
Mistake: the script's `--wait` check misfired, so it ran beside the overnight 4p-cont run and roughly halved that run's speed; simulation counts are fixed, so results don't depend on load.

## Next
Search training stays shelved; ordinary training continues. Whether far more games would generalise is untested.

## Sources
`brass/data.nosync/bench/average-probe/` (results.json, nets; 1.1 GB not copied), `bench/average-probe.log`; `selfplay/LEAGUE.md` "2026-12-14"; transcript d34fba56 04:06–04:38Z, 14:30Z Dec 14. High confidence.
