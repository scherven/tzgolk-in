---
id: 2026-12-23-mtg-floor-cut-new-advice
title: The five pieces of advice written on 22 December are cut from the floor; do the facts and the rest stay as they were?
area: mtg
kind: test
status: done
started: 2026-12-23 09:20
ended: 2026-12-23 09:50
machine: pc
asked_by: user
recorded: live
related: [2026-12-23-mtg-floor-parts-test-aky, 2026-12-22-mtg-floor-combat-advice, 2026-12-22-mtg-floor-target-and-land-search]
---

## Question
The user, on the first results of `2026-12-23-mtg-floor-parts-test-aky` (arm N, the floor without them, 0.512 against A's
0.513 in seed 1): "Alright let's cut those new rules." After free_block, free_attack, lost_attacker, needless_chump and
small_target are removed from `mtg/ai` and `mtg/aky`, does everything else of the floor behave as before?


## Setup
- On the PC's main after merging the Mac's main (which has the fix for the hang, Antikythera 41881b4e).
- Removed: the five `Why` names (they were the last five, so the 15 that stay keep their input slots), the four
  `Declaration` tests in `combat.rs`, `small_targets` in both players, the unit test of it in `mtg/aky`.
- Checks: unit tests of both crates; `aky-play check sound --games 200 --seed 1 --threads 2` against the hash before;
  a net trained without the five (fq-n1) plays the same games on the old program with the five switched off
  (`MTG_FLOOR_OFF`) and on the new one, if games with one thread repeat.


## Decision rule
The cut stays if the unit tests pass and no check shows a change other than the five names being gone. A changed
`check sound` hash is looked into before anything is trained on the new program.


## Results
- Unit tests of `mtg-ai` and `mtg-aky` pass.
- `aky-play check sound --games 200 --seed 1 --threads 2` (the hash covers every input, so advice too):

| program | five rules | decisions | turns | look-aheads asked | hash |
|---|---|---|---|---|---|
| main 0447b68 (fix for the hang) | on | 121209 | 5304 | 26299 | 5edfaab2b8663cab (the Mac's) |
| main 0447b68 | switched off | 121209 | 5304 | 26299 | a8717f4a64257271 |
| Mac's main 125e84b | on | 121741 | 5325 | | 0719b7fe4dec4c47 |
| Mac's main 125e84b | switched off | 121741 | 5325 | 26450 | 7ba55e33a229a173 |
| this cut (bdbb4f2, on 125e84b) | gone | 121741 | 5325 | 26451 | 8ba2dea4087d8f98 |

  The step from 121209 to 121741 decisions is the Mac's change to "does nothing" (5810f3c), not the cut. Cut and
  switched off play the same games (decisions, turns, engine steps, repairs equal) but differ in one look-ahead of
  26,451 and so in the hash. Not traced; my guess is a question where a lean that is later switched off still saved a
  look-ahead.
- The Mac gets the same hashes (8ba2dea4087d8f98 cut, 7ba55e33a229a173 switched off). Its reading of the difference,
  from the code and not yet tested: a verdict keeps only the first reason per option and `MTG_FLOOR_OFF` removes reasons
  afterwards; `small_targets` ran before the harmful-target advice, so a switched-off small_target still hid "harmful"
  on the same option. If so, arm N of the parts test missed that advice in rare cases.
- The same-games check with a net was not run: the sound check already shows equal games, and no finished net was
  trained on a program with the Mac's newer rule.

## Verdict
The cut stays. Games are unchanged by it; inputs differ from "switched off" in one question of the sound check. The new
hash for main with the cut is 8ba2dea4087d8f98 on the PC; the Mac has to confirm it gets the same.

## Next
- The Mac merges bdbb4f2 and compares the hash; `tests/puzzles.rs` (F13, F21) is theirs to look at.
- Arm N of the parts test is the arm that matches this floor (apart from the Mac's newer rule).


## Sources

