---
id: 2026-12-22-mtg-floor-open-measures
title: Open questions about the floor that existing games and one floor run can answer
area: mtg
kind: probe
status: running
started: 2026-12-22 21:50
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-rules-floor, 2026-12-22-mtg-model-small-tests, 2026-12-22-mtg-credit-lambda-ab]
---

## Question
The user, 2026-12-22, on the open questions listed in the game-and-floor summary: "can we measure any more of these? also are
there any other facts to add?" Four things that need no new engine:
1. How much instant-speed play is there in the net's games (the part of the game the floor can't see into)?
2. Would two candidate rules fire often enough to matter: "free block" (a block the blocker survives, declined) as a fact while
   nobody can answer, and "free attack" (nothing can block this creature and the counter-attack is no worse, declined) as advice?
3. In a run trained on the floor, does the net take options the floor advises against, per reason, and how does that change?
4. Does a floor run become certain faster than a run without it, by kind of decision?

## Setup
- 1 and 2: `code/counts.py mtg/data.nosync/lab/sp-steps80` (play-steps i00080, 20,000 games, steps mode, no floor).
- 3 and 4: one run on the floor, `fl-g85-s1` in job `sets-lab`: the recipe of `cl-g85-s1` (`2026-12-22-mtg-credit-lambda-ab`) with
  `--mode 4`, `MTG_FLOOR_QUICK=2`, seed 1, 100 updates of 1,000 games (about 3 hours). Its log gives entropy by kind and, per
  reason, how often an advised-against option was offered and taken. Compared with `cl-g85-s1` at the same update.
- Also from that run, for information only: a match of its averaged net at update 100 on the whole floor against `cl-g85-s1` in
  steps mode, 2,000 deals. Equal updates, not equal machine time (the floor run takes about 5 times as long), one seed: it does
  not replace the four-arm test planned for the faster engine.

## Decision rule
Descriptive, except: a candidate rule is worth writing if the net declines it at least 0.1 times a game (below that it changes
too few decisions to show in training or play). Warning sign for 4: entropy at attack decisions under half of the no-floor
run's at the same update.

## Results

## Verdict

## Next

## Sources
