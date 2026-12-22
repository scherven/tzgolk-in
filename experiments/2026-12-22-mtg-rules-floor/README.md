---
id: 2026-12-22-mtg-rules-floor
title: mtg rules floor (obvious plays first, the net only at real decisions)
area: mtg
kind: pilot
status: running
started: 2026-12-22
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-21-mtg-phase-ai-noeffect, 2026-12-21-mtg-lab-net-study-combat]
---

## Question

The user's new direction (2026-12-22, after the play-expert audit and
`reports/Search and training vs Magic 2026-12-22.md`): stop the
draft/build/play tandem and get play right first. Build a hands-on "floor"
that never misses the obvious (land every turn, lethal attacks, respecting the
opponent's lethal, no do-nothing or harmful casts, uses its mana) and plays the
rest by a simple default; a net is then asked only at decisions the floor
leaves open, and only those become training data. In the user's words: "for
now it's fine if it just plays the sorcery, but that should be marked as a
decision that the net can train on. this should go for casting spells,
attacking player vs planeswalker, choice of targets, etc."

Does the floor (a) solve ~20 hand-built puzzles, (b) cut missed land drops,
unused mana, missed lethals and bad casts to near zero over thousands of games,
(c) beat our old heuristic and phase's AI, on easy constructed decks, mixed
easy-vs-hard and hard (human) decks of all colours, (d) cope with instants,
enchantments and odd cards?

play-steps (the Mac's stage-1 PPO run on the PC) was stopped at iteration 88
for this, on the user's word.

## Setup

Code (committed):
- `mtg/ai/src/floor.rs`: `judge(view, me, candidates, step) -> Verdict`
  (struck options and a forced play, each with a reason), the explorer that
  plays a spell/ability/target to the end of the stack on a copy (wins /
  does nothing / value vs passing), `audit` (the floor's opinion of any
  agent's choice, for traced room games), room agents `floor`,
  `floor:random`, `allin`.
- `combat::FLOOR = 4`: a selfplay seat mode (steps combat + floor). In
  `PlayGame` the floor strikes ids / forces a play before the seat is asked
  (`floor_check`); bots `bot:floor` (heuristic among open), `bot:floor_random`.
  Game logs store modes >= 4 with a flagged wide byte (old logs read as before).
- `mtg_room::game`: `GameSetup.start` (puzzle positions), `until_turn`,
  `EndReason::TurnLimit`, `Decision.a` (auditor note), `set_auditor`.

Plan for the evaluation (PC, one heavy job at a time):
1. Puzzles (~20), graded by outcome (wins this turn / survives / land played
   / card not wasted), written as room event files the dashboard viewer opens.
2. Fixed-deck games with traces: floor vs heuristic, floor vs phase
   (`phase:hard:play=1`) on easy constructed decks, easy-vs-hard both ways,
   hard (human decks, all colours). Metrics per agent from traces: missed land
   drops, unused mana, auditor notes (missed lethal, broke swing_back /
   survive / does_nothing / harmful / cancel).
3. Selfplay arena (`mtg-play arena`): bot:floor vs bot:heuristic and bot:phase.
4. Morning report: `reports/Rules floor 2026-12-22.md`.

Progress notes (for the scheduled check-ins at 02:23 and 07:23):
- 01:00 floor.rs written, first build running.

## Decision rule

The floor is a usable base if it solves at least 18/20 puzzles, its own
games show ~0 missed land drops and ~0 auditor violations, and it beats the
old heuristic clearly (>= 60%) and phase's AI at least evenly on easy decks.
Otherwise report what fails and fix before any training on top.

## Results


## Verdict


## Next


## Sources

- `reports/play-expert audit 2026-12-21.md`, `reports/Search and training vs Magic 2026-12-22.md`
