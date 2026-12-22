---
id: 2026-12-22-phase-merge-and-card-fixes
title: Phase upstream merge, card-data regen, ORI/FDN/DSK card fixes
area: mtg
kind: run
status: done
started: 2026-12-22
ended: 2026-12-22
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
| DSK | 4 counting front halves only; 8 with the back halves of two-part cards |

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
- **Fixed in FDN:** Secluded Courtyard, and Divine Resilience's castability in a test (but see the play check). Midnight Snack's refusal could not be reproduced.
- **Fixed in DSK:** Weight Room, Slimy Aquarium, Rickety Gazebo.
- **Tests:** full workspace 65,362 passed, 2 failed (the known phase-ai pair). One test was skipped, `game_state_stack_budget`: it overflows the stack on base too.
- **A regression found and fixed on the way:** the retained-type fix made phase's AI repeat a pointless land activation (`production_scorer_rejects_a_redundant_repeat_under_an_umbra`); fixed in 14c2535128. `cargo ai-gate` was not run.
- **Not done:**
  - First life gain each turn (Cat Collector, Vanguard Seraph): needs an ordinal on life-gain events, about 160 construction sites. The once-per-turn approximation stays.
  - The 10 FDN cards with occasional CastNotCompletable refusals: not investigated.
  - The other unsupported cards each need something the engine lacks, such as a scope on regenerate, a source filter on can't-be-targeted, or spell mastery's "instead" on a later line.

**Play check** (07:26 to 07:40; `code/room-check.sh`, comparison in `code/room-compare.py`): 50 rooms, 600 games of heuristic agents, per row. Passes.

| Engine | Set | Banned | Unfinished | Refusals per 100 games |
|---|---|---|---|---|
| fix 14c2535128 | ORI | 7 | 0 | 0 |
| fix | ORI | none | 0 | 0 |
| fix | FDN | none | 0 | 12 ± 24 |
| fix | DSK | 4 | 0 | 36.8 ± 13 |
| fix | DSK | none | 0 | 40.2 ± 15 |
| base b0bbee8ebc | ORI | 23 | 0 | 0 |
| base | FDN | none | 0 | 12 ± 24 |
| base | DSK | 4 | 0 | 36.8 ± 13 |

- **FDN and DSK games are identical on both engines**, all 600 each, move for move. So the fixes broke nothing there, but these games don't exercise them either: the fixed DSK door halves are rarely drawn (1 to 3 games each) and Secluded Courtyard never was.
- **FDN refusals:** 72 of them are Midnight Snack in one game, the rest single CastNotCompletable. Divine Resilience has none on either engine (drawn in 49 games), so its earlier 292 refusals can't be credited to this branch.
- **DSK refusals:** 1 game in 10 has one. Most are paying for Fear of Exposure and Fear of Isolation (additional costs), then choosing a half of a two-part room. Also on base, so not new.
- The first run (night-queue step 306-b) ended with rc 4 because the night job sets MTG_PHASE to old card data that the vocabulary program can't read. The games were fine; the script now unsets it.

**Ban rule bug found:** the room program looked only at the front of a two-part card, so 63 such cards in the draft pools (4 in DSK, 3 in ORI) were let in although their back half is flagged. That is why the play check bans 4 DSK cards while coverage flags 8. Fixed in `mtg/room/src/cards.rs`; its test passes (`code/room-ban-test.sh`; commit 1da4c42). ORI now bans 9 cards (adds Chandra and Kytheon), DSK 5 (adds Central Elevator // Promising Stairs), FDN none.

## Verdict

The branch meets the rule for merging into base: no test that passed before fails, the remaining ORI gaps are explained, and the no-ban ORI check has 0 unfinished games and 0 refusals. Merged about 07:50: `tzgolk/base` fast-forwarded from b0bbee8ebc to 14c2535128, local only. Rebuilt by 08:02 with the matching card data (`code/base-rebuild.sh`): 0 new rules tokens, all mtg-room and mtg-ai tests pass. The old card data is in `mtg/data.nosync/lab/phase-data-1221`.

## Next

- Later card fixes stay on `tzgolk/fix-sweep` until the faster engine (`tzgolk/perf`) is settled.
- DSK's additional-cost refusals (Fear of Exposure, Fear of Isolation) and the two-part room choice, before any DSK training.
- FDN: Midnight Snack's repeated refusal, and the CastNotCompletable cards.
- First life gain each turn (Cat Collector, Vanguard Seraph).

## Sources

- `mtg/ORI_CHECK.md`
- `mtg/FDN_AUDIT.md`
- The merge agent's report in this session's transcript (2026-12-21, about 22:30)
- `mtg/data.nosync/regen-2026-12-21.log`
