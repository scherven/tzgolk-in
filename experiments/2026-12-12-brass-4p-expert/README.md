---
id: 2026-12-12-brass-4p-expert
title: 4p-expert, repeated rounds of 64-sim search and a gentle update (expert iteration)
area: brass
kind: run
status: done
started: 2026-12-12 00:52
ended: 2026-12-12 09:11
machine: mac
asked_by: user
recorded: reconstructed (run folder 4p-expert, value_check.py, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-distill-probe64, 2026-12-11-brass-league-vs-cont]
---

## Question
One gentle round on 400 searched games gained +0.23 VP in ~14 min of search, far faster than plain PPO (~+0.04 in that time). Do the gains add up over repeated rounds? The user: "Yes, run it."

## Setup
- Code: `12670b6` (`selfplay/train/expert.py`), `86f1595` (open-file limit), stop fix `1676592`. Pre-flight `code/value_check.py` (uncommitted, copied) checked that adding the value/critic loss (vcoef 0.5) to one round changes nothing (`results/value_check_output.txt`: vc 0 and 0.5 both +0.22–0.23 vs i2603, −0.37/−0.38 vs 4p-a).
- Each round: 400 games with every turn decision searched (`sims=64,k=4,turns=10,play=net`), one gentle update as s400 plus value heads (vcoef 0.5), KL anchor to the previous round's net, then 2,000 deals vs 3 × i2603 and vs 3 × 4p-a. Start i2603. 8 h budget (service `brass-expert`; first launch crash-looped on "Too many open files" and was restarted at 00:52).

## Decision rule
Set before: the bar is 4p-cont after the same 8 hours, +1.48 ± 0.15 vs 3 × i2603 and +0.48 ± 0.20 vs 3 × 4p-a (4,000 deals). If it falls short, drop search training and keep search for play time only.

## Results
| Round | vs 3 × i2603 | vs 3 × 4p-a | departs | entropy |
|---|---|---|---|---|
| 0 | 0 | −0.52 ± 0.27 | – | – |
| 1 | +0.08 ± 0.15 | −0.48 ± 0.28 | 12.1% | 0.505 |
| 5 | +0.05 ± 0.19 | −0.72 ± 0.28 | 12.3% | 0.513 |
| 8 | −1.85 ± 0.23 | −3.75 ± 0.31 | 13.4% | 0.529 |
| 12 | −2.51 ± 0.23 | −1.85 ± 0.29 | 14.3% | 0.546 |
| 16 | −2.70 ± 0.23 | −1.47 ± 0.28 | 15.1% | 0.562 |

~33 min per round (22–34) instead of 15 planned, so 16 rounds. A user script using ~162 GB of memory ran at the same time (suspected, not confirmed, as the cause). `results/log.jsonl`, `results/eval_summary.txt`, `results/brass-expert.log`, `results/config.json`.

## Verdict
Failed against the preset bar: no gain for five rounds, then a decline from round 6 that never recovered vs i2603; the search disagreed with the net more each round. Untested candidate cause: the KL anchor is to the previous round's net, so errors accumulate, with no term rewarding game results. Per the rule, search training was dropped.

## Next
Search kept for play time ([2026-12-12-brass-search-on-styles]). Don't rerun expert iteration in this form; a new attempt would need a game-result term or an anchor to a fixed net, and far more data.

## Sources
`brass/data.nosync/runs/4p-expert` (log.jsonl, eval/, config.json), `runs/brass-expert.log`, `bench/value_check.py`; `selfplay/LEAGUE.md`; transcript d34fba56 05:31–06:30Z and 15:33Z Dec 12. High confidence.
