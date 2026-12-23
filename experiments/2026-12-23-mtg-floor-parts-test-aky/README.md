---
id: 2026-12-23-mtg-floor-parts-test-aky
title: Which parts of the floor help a net learn, on Antikythera (provisional)
area: mtg
kind: test
status: running
started: 2026-12-23 00:30
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-parts-test, 2026-12-22-mtg-engine-switch, 2026-12-22-mtg-model-small-tests]
---

## Question
The same as `2026-12-22-mtg-floor-parts-test`, on the Antikythera player, as the user first asked ("i'd like the four-arm test to
run tonight, on ak. make sure it can distinguish what parts of the floor help as well"): does a net learn more with the floor than
without it in equal machine time, and which parts carry that?

**Provisional.** The session doing the engine switch sent the corrected player at about 00:20 and relayed that the user wants the
PC to run this on it tonight. Still open on the Mac: the whole-game comparison with phase, 100,000 games, and two clean rules
rounds. A fault found there can void these results. Nets and matches of the two engines are never mixed. The long run is not
part of this.

## Setup
- Program: `aky-play` from main 743afc14, Antikythera a238c266 (`tzgolk/layer`), pinned in the job's `bin/`. Its
  `check sound --games 200 --seed 1 --threads 2` gives hash 5edfaab2b8663cab here, the Mac's. The floor always uses the whole
  look-ahead here. The PC's trainctl server was restarted at 00:24 for this (it now reports antikythera@a238c266).
- The phase test (`fp-lab`) was paused for it at 00:23 with A1 done and B1 at update 35 of 150; nothing of it is deleted.
- Speed pilot (`fqpilot-*`, 1,000 games an update): with the floor 7.8 s an update (5.5 s of games, 2.4 s of learning), without
  5.6 s. Ratio 1.4, against 3.8 on phase. No game cut off.
- Job `fq-lab`, runs `fq-*`, queue from `code/make_queue.py`. Recipe: arm A of `mtg/tools/model_tests.py`, from random weights,
  **120 updates of 1,000 games**, three seeds of every arm:

| arm | what |
|---|---|
| A | the whole floor (mode 4) |
| B | no floor (mode 1), equal machine time: 170 updates |
| F | facts only: all advice switched off (`MTG_FLOOR_OFF`) |
| V | advice only: does_nothing, loses_now, wins_now, lethal_attack, survive off |
| N | without free_block, free_attack, lost_attacker, needless_chump, small_target (written 2026-12-22) |
| L | without land, land_first, land_colour |
| O | without play_first, mulligan, keep |
| T | without idle_step, unused_mana, harmful, swing_back |

  Order: A B F V of seed 1, 2, 3, then N L O T of seed 1, 2, 3. About 16 minutes a run: 6.5 hours in all.
- Matches as on phase: every arm against B of its seed under its own switches (2,000 deals, both seats) and against the
  heuristic bot (500 deals); `Bfloor`: B's net with the floor at play time against itself without (1,000 deals).

## Decision rule
Set before the start. The rule of the phase record, with three seeds:
- **The floor helps learning** if A beats B by more than 2 standard errors pooled over the seeds and is ahead in every seed.
  If B beats A by that rule, the floor hurts, and its place in training is rethought before any long run.
- **A part matters** if the arm without it (or with only it) differs from A in its pooled win rate against B by more than
  2 s.e. of the difference. F or V "carries the gain" if it beats B by the rule above and doesn't differ from A.
- Next to every verdict: games cut off in training, games drawn in the match. Parity above 1e-3 makes an arm invalid.
- `Bfloor`, the heuristic matches and the per-reason counts are for information.
- Everything here is provisional until the Mac's open checks pass.

## Results

## Verdict

## Next

## Sources
