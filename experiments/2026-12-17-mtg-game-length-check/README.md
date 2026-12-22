---
id: 2026-12-17-mtg-game-length-check
title: Are our FDN games shorter than 17Lands'? Game-length check on mac-play-dense
area: mtg
kind: audit
status: done
started: 2026-12-17 22:56
ended: 2026-12-17 22:58
machine: mac
asked_by: user
recorded: reconstructed (job folder, report, memory note, session transcript)
related: [2026-12-17-mtg-critic-fix-ab]
---

## Question
The dashboard showed trained nets' games much shorter than 17Lands games. Is that the engine/decks, the net learning to race, or a measurement problem? User: "Why do you think turns per game is lower?" (17:27), "Write the code for these checks" (17:30), "Yeah run the check" (22:55).

## Setup
- Code: `mtg/tools/game_length_check.py` (6986d31); sampling fix in `mtg/tools/run_analyze.py` (b82d806).
- Job: trainctl `glc-mac-play-dense` (config `results/run-config.json`): 7 arena arms of ~400 games on `mac-play-dense` nets i0/i10/i20/i120, argmax, vs bot, and bots vs bots; FDN human decks. ~2.5 minutes.
- Comparison: 791,159 17Lands games.

## Decision rule
Written into the report before running: if `bots` is near 17Lands' length the engine and decks are not the cause; if late nets play shorter games with more attackers, fewer blockers and a lower loser life, the net learned to race.

## Results
(`results/report.md`)

| arm | turns/player | attackers/turn | blockers/turn | no-block share |
|---|---|---|---|---|
| bots | 9.82 | 0.77 | 0.14 | 0.39 |
| net i0 | 14.78 | 0.57 | 0.17 | 0.35 |
| net i10 | 10.36 | 0.81 | 0.21 | 0.19 |
| net i20 | 9.32 | 0.87 | 0.20 | 0.20 |
| net i120 | 8.77 | 0.91 | 0.18 | 0.30 |
| latest argmax | 8.50 | 0.94 | 0.19 | 0.26 |
| 17Lands | 9.31 | | | |

A spread sample of iteration 119's log gave 9.1 turns/player, not the dashboard's 7.7.

## Verdict
Mostly a sampling bug: `run_analyze` replayed the first 48 games of each log, and logs are in finish order (short games first). True trained length ≈ 8.8–9.1 vs 17Lands 9.3. Mild racing at most (attackers 0.57 → 0.91 per turn, blockers flat).

## Next
Fix committed (b82d806). Planned rerun on `fdn-play-gena` after its training was never done (gena was stopped). Lesson in `TRAINING_LESSONS.md`: check an analysis on a known case before reading it.

## Sources
- `mtg/data.nosync/game-length/mac-play-dense/report.md`, `runs/glc-mac-play-dense/`.
- Memory note `game-length-check.md`; transcript `cf083d75-…jsonl` user 17:27, 17:30, 22:55 and assistant 23:00 local.
- Confidence: high.
