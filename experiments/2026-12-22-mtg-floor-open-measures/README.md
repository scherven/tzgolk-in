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
**Counts from no-floor games** (`results/counts.txt`, `results/counts2.txt`; `code/counts2.py` was added after the first
counts, to see how often the same net breaks rules the floor already has). 20,000 games, play-steps i00080. Per step, both
seats together.

Instant-speed play: 22.3 spells and abilities a game; 5.5% on the opponent's turn, 15.4% on the seat's own turn outside its
main phases.

Rules the floor has, as the no-floor net plays:

| rule | the situation, a game | the net goes against it, a game |
|---|---|---|
| lethal attack | 0.90 | 0.022 (2.4%) |
| survive | 0.55 | 0.051 (9.1%) |
| swing back | 0.51 | 0.129 (25.5%) |
| land (passes with a land it could play; an upper bound, it may play it in the second main phase) | 21.3 | 4.3 (20.2%) |

Candidate rules:

| candidate | the situation, a game | the net goes against it, a game |
|---|---|---|
| free block: a block the blocker survives | 1.93 | 0.17 (8.6%) |
| the same, and the blocker kills the attacker alone | 1.51 | 0.125 (8.3%) |
| free attack: nothing can block this creature, counter-attack no worse | 5.67 | 0.76 (13.4%) |
| lost attacker: every possible blocker kills it and none dies, attack not lethal | 3.75 | 0.97 attacks (25.9%) |
| chump block that would leave 10 life or more unblocked | 2.43 | 0.39 blocks (16.0%) |

All five candidates pass the 0.1-a-game bar. The fact bytes don't see tricks, tapping or triggers, so "against the rule" is
the net's choice by the numbers, not proof of a mistake.

**Changed 22:10, before the run started:** it uses the program with the four new pieces of combat advice
(`2026-12-22-mtg-floor-combat-advice`), so the per-reason counts cover them too.

**Floor run** `fl-g85-s1` (questions 3 and 4): queued in job `sets-lab` behind the attack-menu runs; not started when this was
written.

**Changed again 22:35, before the run started:** the program also has the biggest-target advice (`2026-12-22-mtg-floor-target-and-land-search`).

## Verdict

## Next

## Sources
