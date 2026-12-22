---
id: 2026-12-22-phase-merge-and-card-fixes
title: Phase upstream merge, card-data regen, ORI/FDN/DSK card fixes
area: mtg
kind: run
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-ori-check, 2026-12-21-mtg-fdn-misparse-audit]
---

## Question

Can our phase engine take upstream's 132 new commits without losing our fixes, and can the cards found broken in ORI, FDN and DSK be fixed so that ORI is fully playable before DSK? The user: "going straight to dsk is going to be a bad idea. Let's verify on ORI", then "Ok yeah fix those (or queue up the fix after the Mac calms down). Also check fdn again for bad parses just in case; be thorough", then "yeah" to regenerating the card data at 4 threads and starting the fixes.

## Setup

1. Merge: a subagent resolved `mtg/tools/sync-phase.sh`'s 18 conflicts by hand. The result is `tzgolk/base` b0bbee8ebc, with parents 996879e820 (ours) and 7b0c212367 (upstream main). Not pushed.
2. Regenerate: `gen-card-data.sh` (CARGO_TARGET_DIR=mtg/target.nosync, 4 threads, nice 15). Then a release build of mtg-room and mtg-ai, and `mtg-cards tokens --append`. Log: `mtg/data.nosync/regen-2026-12-21.log`.
3. Fixes: one engine agent on a new branch `tzgolk/fix-ori` in its own worktree. Brief: `code/cardfix_brief.md`.

## Decision rule

- **Merge accepted** if the workspace builds and the parser, ast and FDN/DSK engine tests pass. Failures that existed before the merge are allowed if named.
- **A card counts as fixed** only with a test of its behaviour.
- **The fix branch is merged into base** only if:
  - no test that passed before now fails;
  - ORI coverage gaps drop to the cards the agent explains it can't fix;
  - a no-ban ORI play check (set_check, 50 rooms) shows 0 unfinished games and no new refusals.

## Results

**Merge** (b0bbee8ebc):
- Builds clean.
- Tests: parser 14,248/0 failed, ast 639/0, engine lib 16,533/1, phase-ai 3,496/2.
- The engine failure (`canonical_name_is_a_fixed_point_on_every_printed_name`) was stale card data; the regeneration below fixes it.
- The 2 phase-ai failures (X-cost tests) predate the merge: our commit c086b50d23 breaks them.
- **Cat Collector:** we kept our life-gain branch over upstream's strict failure, and two upstream tests were rewritten to match.
- **Curator of Destinies:** we took upstream's full implementation and removed ours.
- **mtg/room and mtg/ai:** needed getter changes (private object fields). The other Mac session did those in a2af269.

**Regeneration** (2026-12-21 23:02; release build done about 00:00):
- 30 new rules tokens appended (55f1759).
- Coverage on the new data:

| Set | Flagged cards |
|---|---|
| ORI | 23 (unchanged) |
| FDN | 0 |
| DSK | 4, down from 8: upstream fixed Weight Room, Slimy Aquarium, Promising Stairs and Rickety Gazebo |

**Fixes:** running.

## Verdict


## Next


## Sources

- `mtg/ORI_CHECK.md`
- `mtg/FDN_AUDIT.md`
- The merge agent's report in this session's transcript (2026-12-21, about 22:30)
- `mtg/data.nosync/regen-2026-12-21.log`
