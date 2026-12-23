---
id: 2026-12-23-mtg-floor-cut-new-advice
title: The five pieces of advice written on 22 December are cut from the floor; do the facts and the rest stay as they were?
area: mtg
kind: test
status: running
started: 2026-12-23 09:20
ended: 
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


## Verdict


## Next


## Sources

