---
id: 2026-12-22-phase-shelved-fixes-merge
title: "Merging the fix branches shelved on 2026-12-16 into the current engine"
area: mtg
kind: audit
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-16-mtg-engine-fix-queue, 2026-12-22-phase-set-sweep, 2026-12-22-midnight-snack-trace]
---

## Question
Can the engine fixes shelved on 2026-12-16 be brought onto the current engine without breaking anything? The user: "May as well work in all that stuff before the engine moves too much."

## Setup
- Branch: `tzgolk/fix-shelved` in `mtg/phase-wt.nosync/shelved`, started from `tzgolk/fix-sweep` 25ced1bec0 (the set sweep plus the faster engine). The shelved branches fork from 3cd2ec0c49, 231 commits back.
- Merged in order: `fix-deferred` (KTK, RTR/M10, ISD/ROE; finished) as 49b861f99d, `fix-khm` (Kaldheim draft) as 2b27426f46, `fix-patterns` (moves offered and then refused; draft) as b5146c2e8d.
- Conflicts: 10, 9 and 3 files, resolved by `code/resolve-*.py`. Generated lists were merged entry by entry against the common ancestor.
- Tests: `code/test-batch.sh COMMIT NAME` through the night queue, in the `ori-build` worktree. Compile check, parser tests, regenerated card data and fixtures, whole workspace.
- Comparison: the sweep's own card data from `306-cardfix-17`, at 25ced1bec0.
- No phase AI arm: this tests rules correctness, not playing strength.

## Decision rule
Same as on 2026-12-16. Merge into `tzgolk/base` only if:
- no test fails that passes at 25ced1bec0 or 67b16c33ba (known failures: two phase-ai X-cost tests; `game_state_stack_budget` is skipped);
- no card supported before becomes unsupported;
- no card names in engine or parser logic.

## Results


## Verdict


## Next


## Sources

