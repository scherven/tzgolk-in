---
id: 2026-12-11-brass-distill-target-check
title: Is the search target good, and can a gentle update learn it? (search_pick + 16-sim distill_probe)
area: brass
kind: probe
status: done
started: 2026-12-11 21:53
ended: 2026-12-11 22:33
machine: mac
asked_by: user
recorded: reconstructed (bench files, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-saux, 2026-12-11-brass-search-repeat, 2026-12-11-brass-distill-probe64]
---

## Question
After saux failed: was the training target (improved policy's argmax, which also scores unsimulated moves) bad, or is the net unable to learn it? The user: "Yes, test it." If the target plays badly it is fixable; if it plays well, distillation may be a dead end.

## Setup
- Code: `5d1239b` (`brass/tools/search_pick.py`, `brass/tools/distill_probe.py`, `pick=target/visited` in `selfplay/src/search.rs`). Commands in `code/session_commands.sh`.
- search_pick: i2603 choosing turn moves by raw net / the search's pick / target argmax / argmax over simulated moves only; 1 seat vs 3 × 4p-a and vs 3 × itself, 300 deals.
- distill_probe (16 sims): 400 searched games, 34k confident targets, KL to the original policy on all other rows, lr 1e-4, 3 epochs; control trained on the net's own sampled moves.

## Decision rule
Stated before: if the target's argmax plays badly, the target is wrong and fixable; if it plays well, distilling this search is likely a dead end.

## Results
| Pick (i2603) | vs 3 × 4p-a | vs 3 × itself |
|---|---|---|
| raw net | −0.49 ± 0.73 | 0 |
| search's own pick | +2.95 ± 0.70 | +5.52 ± 0.53 |
| target argmax (`pick=target`) | +3.39 ± 0.64 | +6.30 ± 0.51 |
| simulated moves only (`pick=visited`) | +3.55 ± 0.65 | +6.43 ± 0.51 |

Target = played move 89% of the time (98.7% on confident rows). Distill probe: held-out agreement with the search 85.8% → 86.0%; vs 3 × 4p-a −0.43 ± 0.73 (start −0.49); control 85.8%, −0.82 ± 0.69. Files: `results/search_pick.jsonl` (first 7 rows), `results/search.json`, `results/self.json`.

## Verdict
The agent's guess was wrong: the target is good (+3.4 VP), but a gentle update learns almost nothing from 400 games. The saux collapse was most likely the row weighting, not a bad target.

## Next
Check whether the search's departures are repeatable ([2026-12-11-brass-search-repeat]).

## Sources
`brass/data.nosync/bench/search_pick.jsonl`, `bench/pick-probe/`, `bench/distill-probe/`; `selfplay/LEAGUE.md` "Why distillation fails"; transcript d34fba56 00:10Z and 03:33Z Dec 12. High confidence.
