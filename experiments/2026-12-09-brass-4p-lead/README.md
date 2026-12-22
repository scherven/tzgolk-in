---
id: 2026-12-09-brass-4p-lead
title: 4p-lead, training on own score minus the best other seat
area: brass
kind: run
status: done
started: 2026-12-09 15:48
ended: 2026-12-10 05:35
machine: mac
asked_by: user
recorded: reconstructed (run folder, h2h data, LEAGUE.md, transcript d34fba56)
related: [2026-12-09-brass-4p-a-b, 2026-12-10-brass-exploiters]
---

## Question
The user: "Above all the net should be flexible enough to respond to novel strategies; it should be taking its opponents actions into account. Maybe training on win percentage will help with that?" Proposed instead: margin vs the best opponent (leader-relative), which keeps a graded signal and makes the leader's points cost 3× more. Does it beat 4p-b, and adapt better to 4p-a's style?

## Setup
- Code: `afe7876`/`fd05ddc` (`ppo.py --target lead`, new `critic_lead` head, `--warmup 20` critic-only warm-up after a test run collapsed 122 → 87 without it). Campaign `brass/ai/campaigns/lead.json`, init 4p-b i780.
- Head-to-head watcher `brass/tools/h2h_watch.py` (`ed61307`), service `brass-h2h`: at k = 0, 200 … 1,600 iterations after the branch, six lineups of 1,000 deals, each net vs the other at equal training since the branch, and vs 4p-a; 4p-b vs 4p-a as control.
- Run stopped at i2072 (deadline + Mac pause).

## Decision rule
Set at 23:06 Dec 9 before results: good if lone 4p-lead goes above about +1 VP and > 25% wins vs 4p-b (win share rising faster than margin counts); for adaptation, its gain vs 4p-a should exceed 4p-b's control row (e.g. +4 vs +2). Both near 0 or negative = no.

## Results
| Lone net vs 3 others | k=0 | 200 | 400 | 800 | 1600 |
|---|---|---|---|---|---|
| 4p-lead vs 3 × 4p-b | 25%, 0 | 20.7%, −1.7 | 21.1%, −1.9 | 20.7%, −1.8 | 20.5%, −2.0 |
| 4p-b vs 3 × 4p-lead | 25%, 0 | +0.5 | +0.5 | +0.4 | – |
| 4p-lead vs 3 × 4p-a | 29.9%, +2.0 | −3.5 | −4.8 | −4.3 | 24%, −0.3 |
| 4p-b vs 3 × 4p-a (control) | +2.0 | −2.9 | −1.0 | −1.2 | +1.2 |

(± about 0.4 VP per cell, 1,000 deals.) Habits within noise of 4p-b at matched training (+0.1 canal loans; Pottery III 0). BrassZero: +61 to +72 VP. Data: `results/4p-lead.jsonl`, `results/habits-4p-lead.jsonl`, `results/eval_summary.txt`.

## Verdict
No. The lead target lost ~1.8 VP to 4p-b, its win share fell (~21%), it adapted worse to 4p-a, and it didn't change how the net plays. Recommendation (accepted): stay on mean margin.

## Next
4p-lead i2070 became a league opponent. Don't retry the lead target without a new reason. Win-only target was argued against (sparse at 4p) and never run.

## Sources
`brass/data.nosync/runs/4p-lead`, `brass/data.nosync/h2h/4p-lead.jsonl`, `brass-lead.log`, `habits/4p-lead.jsonl`; `selfplay/LEAGUE.md` Results 2026-12-10/11; transcript d34fba56 (20:44Z, 23:06Z Dec 9; 02:39Z, 14:37–14:39Z Dec 10). High confidence.
