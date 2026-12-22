---
id: 2026-12-22-mtg-floor-responses-speed
title: mtg floor look-ahead with instant responses, floor speed, fair vs cheating phase
area: mtg
kind: test
status: running
started: 2026-12-22
ended: 
machine: both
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
**On the Mac, 2026-12-22 afternoon** (after the merge 83a40cc; net i00080 on the floor against itself, set FDN; another session's work ran on the same
computer, so the seconds are rough and only rows timed together compare). Both ways are judged on the same decisions in one program
(`MTG_FLOOR_COMPARE`, 23708d3), so the differences are exact.

| Look-ahead | Decisions | Floor's word differs | Time spent judging |
|---|---|---|---|
| Target choices no longer played twice | 10,000 | 0 | 81.5 s against 93.4 s |
| Stop a line once it can't matter (alpha-beta) | 12,000 | 11, nearly all hints | no fewer engine actions: dropped |
| 1 response instead of 2 | 14,000 | 6 | 7% less |
| no responses | 14,000 | 181 (1.3%), about 10 of them wrong "does nothing" bans | 2.4 times less |
| `MTG_FLOOR_QUICK=1` | 14,000 | 32, all hints | 52.7 s against 85.5 s |

- 160 games, 8 threads, timed one after another: 32.0 s merged floor, 26.5 s without the double check, 18.4 s with a first version of quick (before
  the rule below; the final one is a little slower).
- That first version of quick lost puzzle H04 (two burn spells): the win comes from answering one's own spell. It now looks at everything while the
  opponent is at 10 life or less.
- Puzzles after the change: floor 31/31, flash 4/4, easy 20/20, medium 16/20, hard 16/20, open 6/6. The final quick mode gives the same scores on all six sets.
- What is left is mostly real play in the engine: a bit over half of the look-ahead is carrying out actions, over a third is listing what is legal.

**A cheaper look-ahead, `MTG_FLOOR_QUICK=2`** (2026-12-22, about 14:10 to 14:35; scripts in `code/`). In training on the PC the floor took 89 of 113 s. Of judging time in 80 games:
54% spells and abilities at priority, 25% targets, 13% dealing the hidden cards anew, 1% attacks and blocks. Inside the engine a third is copying, spread over many places.

| Saving | |
|---|---|
| No new deal of the hidden cards when nothing is played forward | 44% fewer deals; also in the normal mode |
| A second look only where a ban or a win hangs on it | hints are read more roughly |
| Near a win, only the seat's own responses in the first look | the opponent's can't make a win |
| Above 10 life, the first target that makes a spell worth its cost settles it | |
| Another copy of the same card isn't looked at again; the engine isn't asked beforehand which answers are legal | |

| Compared with | Decisions | Bans or forced plays that differ | Hints that differ | Time judging |
|---|---|---|---|---|
| Level 1 | 18,000 | 0 | 97 | 22.4 s against 38.4 s |
| The whole look-ahead | 18,000 | 0 | 86 | 17.1 s against 41.3 s |

- Whole matches, three rounds, 100 games, 8 threads: 4.3 to 5.1 s at level 2, 5.8 to 9.5 s at level 1, 1.6 s without the floor. Processor time 31% less than level 1.
- All six puzzle sets score as before, at level 2 and with the whole look-ahead. 120 games had the same results at all three levels (the old net doesn't read hints).
- **Found on the way:** the floor's thinking counted towards the 5 s of engine time after which a game is a draw. 4 to 8% of the PC's training games with the floor were cut off, 0.2% without it.
  Fixed in 34fa308 (own limit of 60 s).
- Left: `unknown_hidden_pool` in phase copies whole card definitions; borrowing them would save about 7% more. Targets are looked at when a spell is weighed and again when they are chosen.

**Not measured yet:** speed on the PC, floor against heuristic with responses (500 games), the fair against the cheating phase.

## Verdict
Speed part: training uses `MTG_FLOOR_QUICK=2`; play in rooms keeps the whole look-ahead. Responses stay: without them the floor wrongly bans
plays. The other two questions are open.

## Next
PC speed comes from the pilots of 2026-12-22-mtg-model-small-tests. The two open questions belong to the PC's session.

## Sources

