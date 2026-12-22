---
id: 2026-12-22-mtg-floor-responses-speed
title: mtg floor look-ahead with instant responses, floor speed, fair vs cheating phase
area: mtg
kind: test
status: running
started: 2026-12-22
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-rules-floor, 2026-12-22-mtg-floor-ablation]
---

## Question

User asks (2026-12-22): (1) let the floor's look-ahead include instant-speed
responses ("that will be important later"); (2) make the floor faster;
(3) play against a phase that doesn't cheat.

(3) was already the case: `phase:hard:play=1` (used in every floor eval)
resamples the opponent's hidden cards before each phase decision
(room/src/phase_agent.rs); bare `play` is the cheating arm. Question here:
how much does the cheating arm gain over the fair one, and how do our
agents fare against each.

Does adding responses change the floor's verdicts, puzzles or results, and
at what cost? Where does the floor spend its time, and how much faster can
self-play collect in mode 4 get (15.3 games/s vs 42.8 in mode 1)?


## Setup

Look-ahead (ai/src/floor.rs Explorer): with something on the stack, the
player with priority chooses among passing, casting and non-mana abilities
(at most 2 responses per line); the seat's choices at their best for it,
the opponent's at their worst for it; "does nothing" read only on lines
without the seat's own responses. MTG_FLOOR_PROF=1 prints time by decision
kind. Speed: code/collect_speed.sh. Games and puzzles: trainctl jobs (see
Results).


## Decision rule

Responses: keep if puzzles don't drop and floor vs heuristic (500 HH) stays
within 3 points. Speed: any change kept only if verdicts on a fixed 300-game
seed are unchanged (or changes are explained). Fair vs cheating phase:
report the gap, no decision.


## Results


## Verdict


## Next


## Sources

