---
id: 2026-12-22-phase-set-sweep
title: Phase card fixes set by set, newest first: TRK, FRA, HOB, MSH
area: mtg
kind: run
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-phase-merge-and-card-fixes]
---

## Question

Which cards in the four newest draft sets (TRK, FRA, HOB, MSH) does our phase engine play wrong or not at all, and can they be fixed? This is the first stretch of the set-by-set sweep that follows the ORI/FDN/DSK fixes. MBC is skipped (not a draft set).

## Setup

- Branch `tzgolk/fix-sweep` (worktree `mtg/phase-wt.nosync/sweep`), cut from phase commit 14c2535128. Not pushed, not merged.
- Brief: `code/sweep_brief.md`. Starting data: the card and coverage data of the ORI/FDN/DSK run.
- `code/gaps.py` lists the flagged cards of each set's booster pool; each flag is judged against the Oracle text. Fixes are written by shared cause, commons and uncommons first.
- Builds and tests run as batches in the night queue (`306-cardfix-N`, N from 11), written by `code/mkbatch.py`.
- Flagged at the start: TRK 49 of 341, FRA 7 of 295, HOB 10 of 193, MSH 38 of 339.

- **Since 13:35 on 2026-12-22** the sweep runs as two writers and a tester (`mtg/SWEEP_PLAN.md`, `mtg/tools/card_tester.py`), asked for by the user. Writer `a` (`tzgolk/cards-a`) has TRK, FRA, HOB and MSH; writer `b` (`tzgolk/cards-b`) starts at SOS. Only the tester moves `tzgolk/fix-sweep`. Flagged at the start: SOS 20 of 346, TMT 17 of 215, ECL 17 of 298, TLA 23 of 347, SPM 20 of 232, EOE 21 of 321.
- The tester was tried first on a toy repository with a stand-in for cargo: eight hand-overs (good, clashing, not compiling, failing a parser test, losing a card, and two that only fail together). Each guilty one came back and the innocent ones were accepted.

## Decision rule

- A card counts as fixed only when a test of its behaviour or its parse has passed.
- After each data regeneration the full list of supported cards is compared with the starting data, and every card that lost support is explained or repaired.
- A flag is a false alarm only if the parse was read against the Oracle text and is right.

## Results

**Interim, 07:25: nothing passes yet.** 11 commits on `tzgolk/fix-sweep` (HEAD a2dc403831), about 3,400 lines added, with 32 new engine card tests (20 MSH, 12 TRK), all untested.
- `306-cardfix-12` (commit c3dc46dca2) failed: a compile error in `casting_costs.rs` stopped the engine tests and the data regeneration, and the parser test program aborted.
- `306-cardfix-13` (HEAD) is queued behind the play check of the ORI/FDN/DSK fixes.

**Interim, 12:56 (state for a restart).** Branch at 25ced1bec0, everything committed. It includes the faster engine (merged in f6a4f78466).
- Flagged cards in the pools, from the card data of `306-cardfix-17`: TRK 49 -> 21, FRA 7 -> 3, HOB 10 -> 6, MSH 38 -> 11. Not yet known: how many of the 41 left are false alarms, and whether any card lost support.
- Parser tests at 25ced1bec0: 14,288 passed, 0 failed, including the `distribute_cardinality` test that ran out of stack before.
- **Untested:** the engine and AI tests at 25ced1bec0 (`306-cardfix-17`, paused for another compile and due to start over). Batch 15 (0632024189) had four new failures to confirm fixed: `teamwork_modes`, `taster_of_wares_reveals_exactly_x_and_exiles_one_of_them`, `patient_naturalist_creates_no_treasure_when_a_land_is_put_into_hand`, `a_divided_override_announces_its_own_targets`. The last still failed at f6a4f78466.
- **Stacked on top:** `tzgolk/fix-shelved` (the fixes shelved on 2026-12-16), see `2026-12-22-phase-shelved-fixes-merge`. Neither branch is merged into `tzgolk/base`.

## Verdict


## Next

1. Finish these four sets: batch 17's result, then the per-set table (flagged, real, fixed, left with reason, false alarms).
2. Next sets (claimed through the tester), in order: SOS (Secrets of Strixhaven), TMT, ECL, TLA. Recompute the order from SetList first, as the brief says.
3. Merging into `tzgolk/base` is done by the session that runs the shelved-fixes merge, not by the sweep.

## Sources

