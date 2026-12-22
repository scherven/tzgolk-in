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

## Decision rule

- A card counts as fixed only when a test of its behaviour or its parse has passed.
- After each data regeneration the full list of supported cards is compared with the starting data, and every card that lost support is explained or repaired.
- A flag is a false alarm only if the parse was read against the Oracle text and is right.

## Results

**Interim, 07:25: nothing passes yet.** 11 commits on `tzgolk/fix-sweep` (HEAD a2dc403831), about 3,400 lines added, with 32 new engine card tests (20 MSH, 12 TRK), all untested.
- `306-cardfix-12` (commit c3dc46dca2) failed: a compile error in `casting_costs.rs` stopped the engine tests and the data regeneration, and the parser test program aborted.
- `306-cardfix-13` (HEAD) is queued behind the play check of the ORI/FDN/DSK fixes.

## Verdict


## Next


## Sources

