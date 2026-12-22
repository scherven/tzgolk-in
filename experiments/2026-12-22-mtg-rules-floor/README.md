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
- 01:10 built; committed eeb0ef2. First puzzles: floor 19/20, heuristic 11/20.
- 01:15 the user asked for 20 puzzles per difficulty, kept as a benchmark:
  mtg/puzzles/{easy,medium,hard}.json. Setup now moves cards with the engine's
  debug MoveToZone (raw), sides may start with a graveyard.
- 01:25 floor rules added: LandColour, Nothing for targets/X (value-based when
  the spell is already on the stack), modes/X/optional costs judged like
  targets. Puzzles: floor easy 20/20, medium 16/20, hard 15/20; heuristic
  11, 14, 13. The floor's misses are judgement calls left open for the net
  (double block, X size, trade-down blocks, sequencing haste, kicker burn
  sums, counter-magic timing, Bushwhack mode, reanimation target).
- 01:28 engine panic "pending trigger construction must retain its firing
  carrier" when exploring an ETB-trigger spell on a player's view (Banishing
  Light): explore now catches panics as unknown. About 10 caught per game:
  being chased (engine refusals are reported, not fixed).
- 01:31 trainctl job floor-eval (15 pairings x 500 traced games, code/eval-steps.json).
- 02:05 floor-eval done (first floor version). floor vs heuristic 66.8% (easy) /
  61.9% (human); vs phase 49.8 / 58.4 / 46.5 / 48.3 (EE/EH/HE/HH); the
  play-steps net i00080 beats the floor 65%.
- 02:08 caught explore panics traced to phase's viewer filter (strips
  pending_trigger_firing / stack_trigger_firings): trigger target/mode choices
  are no longer explored; judge and audit catch panics. net agents take the
  floor (net:...,floor). floor-eval2 started.
- 02:20 self-play collect in mode 4 (40 games): records 3051 = open decisions
  3051; 1268 forced moves not recorded.
- 02:30 auditor marks open decisions (open:N), viewer badge; puzzles/open.json
  (instant or sorcery, player or planeswalker, target, mode, block) 6/6.
- 02:33 a net+floor game looped: free-cast offer -> Eaten Alive -> cancel at
  its sacrifice cost -> offered again. Cancel is now struck at every prompt of
  a cast. floor-eval2 stopped; floor-final (all pairings + puzzles for six
  agents, code/final-steps.json) started 02:36 with the final binary.
- 02:40 ppo.py --mode 4 smoke run (2 iterations, 200 games): parity 1.5e-4,
  66 decisions per game (play-steps: 103).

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
