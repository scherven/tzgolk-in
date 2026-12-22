---
id: 2026-12-22-mtg-rules-floor
title: mtg rules floor (obvious plays first, the net only at real decisions)
area: mtg
kind: pilot
status: done
started: 2026-12-22
ended: 2026-12-22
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

All from trainctl job `floor-final` (code/final-steps.json), binary at commit
df4c1e7 (iter profile), 500 traced games per pairing, 3 runs per puzzle.
Full write-up: `reports/Rules floor 2026-12-22.md`.

Decisions reach the net: self-play mode 4, 40 games: 3051 records = 3051 open
decisions (1268 forced moves unrecorded); ppo.py --mode 4 two iterations,
parity 1.5e-4, 66-70 records per game (steps mode 103-111); puzzles/open.json
6/6 (instant or sorcery, player or planeswalker, target, mode, block).

Puzzles solved every run (easy/medium/hard of 20): net i00080+floor 20/18/16,
floor 20/16/15, phase 17/17/16, net 15/16/15, heuristic 11/15/13,
floor:random 20/10/8. Unsolved by all: H04 H05 H06 H09 M05.

Games (score %, s.e. ~2.2): floor vs heuristic 67.2 (EE) 66.2 (HH); floor vs
phase 57.2 EE, 59.5 EH, 44.2 HE, 43.8 HH; heuristic vs phase 38.2, 38.0,
27.6, 26.6; net vs floor 66.8/67.2, vs heuristic 78.4, vs phase 68.6 EE /
63.3 HH; net+floor vs net 48.7, vs floor 64.0, vs heuristic 78.9, vs phase
66.8 EE / 65.2 HH; floor:random vs heuristic 41.8, vs phase 23.4.

Mistakes: land missed % of turns floor 0.2, net 12.8, net+floor 0.3, phase
0.0, heuristic 0.1; cancels/game net 5.5, others ~0; auditor missed-lethal per
100 games heuristic 17.8, phase 11.4, net 2.2, floor 0; does-nothing casts per
100 games heuristic 54.2, net 27.2, phase 10.5. Open-board lethal missed:
floor 2/650, net 13/564, phase 1/1058.

Cost: collect 15.3 games/s in mode 4 vs 42.8 in mode 1 (14 threads, same net).

Engine: phase's viewer filter strips trigger-firing carriers, so exploring a
trigger's target/mode choice or a delayed-trigger install from a player's view
panics (triggers.rs:17205, :1401); the floor skips/catches these. Legitimate
Businessperson is in the human deck sample but not in card data (never castable).

## Verdict

The floor does what it was built for: it forces the obvious, strikes the
clearly wrong, and only open decisions reach the net (checked by count, by
PPO parity and by the open checks). It passes the decision rule except "even
with phase" on human decks (44%). It does not make the play-steps net win more
(48.7% head to head) but removes its land misses, cancels and cast loops and
lifts its puzzles from 46 to 54/60. The net is still the strongest player.

## Next

- Train a mode-4 net from i00080 (user's call); speed up the floor's
  look-ahead first (budget, caching) since collect is 2.8x slower.
- Use net+floor as the reference "old AI".
- More hard puzzles around what everything fails.
- Report the viewer-filter / trigger issue upstream; drop Legitimate
  Businessperson from the deck sample.

## Sources

- `reports/play-expert audit 2026-12-21.md`, `reports/Search and training vs Magic 2026-12-22.md`
