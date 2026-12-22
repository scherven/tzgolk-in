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
| DSK | 4 by my count, which was wrong: the same data flags 8 (see Fixes) |

**Fixes** (branch `tzgolk/fix-ori`, 26 commits, HEAD 14c2535128; finished 04:45, not merged). The commit subjects say "untested" because they were written before each test batch; batches 9 and 10 tested them.

Coverage, counting every card in the set and not just the draft pool:

| Set | Supported before | Supported after | Still unsupported |
|---|---|---|---|
| ORI | 251/278 | 269/278 | Alhammarret, Chandra Roaring Flame, Dark Dabbling, Gaea's Revenge, Gideon Battle-Forged, Infinite Obliteration, Necromantic Summons, Nissa's Pilgrimage, Talent of the Telepath |
| FDN | 510/517 | 512/517 | Darksteel Colossus, Dryad Militant, Gate Colossus, Ordeal of Nylea, Steel Hellkite (none in the draft pool) |
| DSK | 291/299 | 294/299 | Coordinated Clobbering, Paranormal Analyst, Promising Stairs, The Tale of Tamiyo; The Jolly Balloon Man is a false flag |

- Across all 36,354 cards: 25 became supported, none lost support (coordinator's comparison of the two coverage files). 39 cards' parses changed.
- **Fixed in ORI:** Swift Reckoning, Chandra's Fury, Chandra Fire of Kaladesh, Prism Ring, Gilt-Leaf Winnower, Goblin Glory Chaser, Honored Hierarch, Enshrouding Mist, Suppression Bonds, Vine Snare, Touch of Moonglove, Nissa Sage Animist, Kothophed, Erebos's Titan, Jace Telepath Unbound.
- **False flags cleared:** Joraga Invocation, Sentinel of the Eternal Watch, Send to Sleep.
- **Fixed in FDN:** Secluded Courtyard, Divine Resilience's cast refusal. Midnight Snack's refusal could not be reproduced.
- **Fixed in DSK:** Weight Room, Slimy Aquarium, Rickety Gazebo.
- **Tests:** full workspace 65,362 passed, 2 failed (the known phase-ai pair). One test was skipped, `game_state_stack_budget`: it overflows the stack on base too.
- **A regression found and fixed on the way:** the retained-type fix made phase's AI repeat a pointless land activation (`production_scorer_rejects_a_redundant_repeat_under_an_umbra`); fixed in 14c2535128. `cargo ai-gate` was not run.
- **Not done:**
  - First life gain each turn (Cat Collector, Vanguard Seraph): needs an ordinal on life-gain events, about 160 construction sites. The once-per-turn approximation stays.
  - The 10 FDN cards with occasional CastNotCompletable refusals: not investigated.
  - The other unsupported cards each need something the engine lacks, such as a scope on regenerate, a source filter on can't-be-targeted, or spell mastery's "instead" on a later line.

**Play check before merging:** queued 05:20 as night-queue steps `306-a-room-build` and `306-b-room-check` (`code/room-build.sh`, `code/room-check.sh`), to run after the other session's timings.
- 50 rooms (600 games) of heuristic agents per set and arm: the fix branch with its still-unsupported cards banned (ORI, FDN, DSK), the fix branch with nothing banned (ORI, DSK), and base b0bbee8ebc (ORI, FDN).
- The program is an `iter` build (32 code units, shared generics), not a release build, so compare its refusals and unfinished games with base, not its speed.

## Verdict


## Next


## Sources

- `mtg/ORI_CHECK.md`
- `mtg/FDN_AUDIT.md`
- The merge agent's report in this session's transcript (2026-12-21, about 22:30)
- `mtg/data.nosync/regen-2026-12-21.log`
