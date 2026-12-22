---
id: 2026-12-22-holiday-puzzle-baseline
title: Puzzle scores of the players the holiday nets will be compared with
area: mtg
kind: probe
status: done
started: 2026-12-22 14:01
ended: 2026-12-22 14:02
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-mtg-rules-floor, 2026-12-22-mtg-floor-responses-speed, 2026-12-22-mtg-model-small-tests]
---

## Question
How many puzzles do the old net, the rules floor alone and phase's AI solve today? The holiday report page shows each finished net next to them.
User, 2026-12-22, on adding puzzles, warning signs and three more parts to the page: "Yeah those sound good."

## Setup
- `python3.12 mtg/tools/holiday_report.py puzzles --baseline`, with the `mtg` program built on 2026-12-22 13:43 (engine `tzgolk/base` 67b16c33ba).
- The 95 puzzles of `mtg/puzzles` floor, flash, easy, medium and hard. `open.json` is left out. Three tries each; solved means all three.
- Players: `net:play=RUNS/play-steps/nets/i00080.safetensors+floor` (the old net), `floor`, `phase:hard`. Whole floor (`MTG_FLOOR_QUICK=0`), seed 1.

## Decision rule
None: a yardstick. A new net that fails a puzzle the net before it solved is a warning sign in MODEL_TRAINING_PLAN.md.

## Results
| Player | All 95 | Basics 31 | Flash 4 | Easy 20 | Medium 20 | Hard 20 |
|---|---|---|---|---|---|---|
| The old net, on the floor | 87 | 29 | 4 | 20 | 17 | 17 |
| The floor alone | 87 | 31 | 4 | 20 | 16 | 16 |
| Phase's AI (hard) | 70 | 27 | 4 | 11 | 15 | 13 |

The floor's scores match those in 2026-12-22-mtg-floor-responses-speed. All of it took 12 seconds with 5 threads. A run just before gave the same numbers, and
the old net without the floor 76 (27, 3, 15, 16, 15). `results/puzzles-solved.json` names the solved puzzles.

## Verdict
The floor alone already solves as many as the old net on it, so the total says little about a net. Look at medium and hard, and at puzzles lost between nets.

## Next
Each check-in adds a row for a finished run.

## Sources
`results/puzzles.json`, `results/puzzles-solved.json`; code in `mtg/tools/holiday_report.py`.
