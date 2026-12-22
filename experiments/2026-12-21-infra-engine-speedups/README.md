---
id: 2026-12-21-infra-engine-speedups
title: Making phase (the Magic engine) faster without changing a game
area: infra
kind: test
status: done
started: 2026-12-21 18:20
ended: 2026-12-22 11:15
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-infra-selfplay-runner-speedups, 2026-12-21-mtg-play-steps, 2026-12-16-infra-build-profile-iter, 2026-12-21-mtg-next-bridge-phase0]
---

## Question
"is it possible to speed up any more parts of the process?" (user, 2026-12-21, as quoted in `2026-12-21-infra-selfplay-runner-speedups`). Self-play and search spend nearly all their time inside phase: 41% listing legal plays and 42% applying actions, against 3% for the net. Can phase be made faster without changing any game? If so, every later run, search and test gets more games from the same machine.

## Setup
- **Base:** phase at b0bbee8ebc (0.149.0, `tzgolk/base`). The work began on 996879e820 (0.146.0) and was moved on 2026-12-21 between 22:30 and midnight, before any changed engine had run.
- **Code:** ten commits, one per change, and the merge onto the new base, on branch `tzgolk/perf` (HEAD 66ad1631e7; the first check ran e7c298832d), worktree `mtg/phase-wt.nosync/perf`, never pushed. The state before the merge is `tzgolk/perf-0146` (7d0f60c181).
- **Player:** commit a2af269, which reads 0.149's getters.
- **Old arm:** that player on b0bbee8ebc, with my measuring hooks (`code/harness-old.patch`).
- **New arm:** the same player and hooks on the changed engine (`code/harness-new.patch`). The player calls `apply_ai_action_proposal_undisplayed`, a one-line change.
- **Build:** profile `iter` with its standard settings for both arms (opt-level 3, no link-time optimisation, 256 code units, incremental files). Two compiles of the changed engine on the Mac (0.146), with incremental files off, were stopped by my watchdog at 10 GB (after 219 s) and at 14 GB (after 1,167 s). Tonight's builds are made on the Mac from exported sources, `code/build.py`. The merged engine passes the compiler's type check with `phase-ai`, `draft-core` and our player, under both sets of hooks (2026-12-22 00:24 to 00:32, 6.5 GB at most).
- **Checks:** `mtg/tools/engine_check.py`. Steps A to D ask whether play is identical, step E times it. Its header has the steps, the build commands and the 9 nets and decks with their SHA-1s. Fresh logs: the old arm plays 3,600 games (FDN, DSK, KTK; mode 0 and 1; seeds 1 to 6), and both arms replay them. Logs from 0.146 are not used.
- **Card files:** not pinned, because each engine needs its own. The script writes down their SHA-1s, points both arms at the same files, and stops if one changes. On 2026-12-21 at 23:16 they were card-data.json 50fd732722 and coverage-data.json 6485145ac6 (both made by b0bbee8ebc at 23:02, by another session) and draft-pools.json c4f87d6a77 (from 16 December).
- **Nets:** the c08 nets (mode 0) and the `steps` nets (mode 1: combat one creature at a time).
- **Control, on the Mac with 0.146:** the old engine against itself. 1,800 self-play games (18 runs of 100) and the fingerprints of 1,701 replays (184 of them with sampled worlds) were all equal. Cycles of two runs differed by a factor of 0.88 to 1.06, instructions by 0.995 to 1.004.
- **Scratch scripts,** in `code/`:
  - profile readers: `rest*.py`, `tree.py`, `split.py`, `names.py`, `replays.py`
  - the commit stack: `stack.py`, `commit_stack.py`
  - the hooks' making: `port_hooks3.py`, `port.py`, `portable.py`, then `port_a2af269.py` for the new player
  - the Mac's drivers: `identity.py`, `hashes.py`, `build.sh`, `check.sh`, `guard.py`, `typecheck.sh`, then `build.py` for 0.149
  - reading upstream's changes: `callees.py` and `callees2.py`, `moved.py`, `fn.py`, `typedef.py`, `fields.py`, `updiff.py` and `updiff_gap.py`, `tapped_statics.py` and `tapped_sets.py`
  - `job.py` and `job-config.json`: tonight's order as one trainctl job, `mtg/data.nosync/runs/engine-check`; `speed_extra.py`: search timing and games per second on 10 threads
  - where the machine code comes from: `crates.py`, `stage.py`, `unused.py`, `modules.py`, `dups.py`, `serde.py`, `features.py`, `dropped.py`, `est16.py`. `dups.py` compares names without their hashes, so its counts of repeated serde code are too high.
  - `standin.py`, a small program in `mtg-play`'s place, for testing the flow of `engine_check.py`

## Decision rule
Written 2026-12-21 21:32, before any changed engine had been built.
1. **Identical play.** Same seeds must give equal record files, every logged game must replay to its result, and at every decision the legal moves, the net's inputs, the whole state and the seat's view must be equal. Only the fields a screen reads may differ. One difference means the set is not offered: find the change by bisection, then repair or drop it.
2. **Gain.** Offer the set for merging if the 95% interval of cycles per game, new over old, lies below 0.95 for self-play in mode 1, which is how tonight's run trains.
3. **Per change.** A change whose hot spots shrink by less than 1% of the old engine's time is named as small, and the coordinator decides whether to keep it.
4. **Build options** (profile-guided optimisation, `target-cpu=native`) are measured and reported only. Worth proposing from 5% fewer cycles on top.

What was known by then: a profile of the unmodified engine (0.146), and from it a guess of 38% to 45% less time.

Amended 2026-12-21 22:20, still before any changed engine had run: Windows counts no cycles, so on the PC rule 2 uses CPU seconds, with the same limit of 0.95.

Amended 2026-12-22 00:40, with nothing run on 0.149 yet:
- "Every logged game must replay" now means the games that the old arm plays for this check. A game that replays on neither side is counted, and more than one in a hundred of a log fails the step.
- Both arms moved from phase 0.146 to 0.149, and from the PC to the Mac: the user wants nothing started on the PC tonight. So rule 2 uses cycles again.
- The other rules stand, for 0.149.

Amended 2026-12-22 01:00, still before any changed engine had played a game:
- Both arms are built with one setting, the winner of `2026-12-22-infra-compile-time`. The first NEW build (`iter`, 256 units) is kept as `bin/new-iter256` and is not used for the verdict.
- Added, reported only: search-like work on one thread, and games per second on 10 threads (`speed_extra.py`). The verdict stays with cycles per game in mode 1.

Amended 2026-12-22 06:01, after the first check had failed and its causes were known, before the second check (`code/check2.sh`):
- **Old arm:** no longer the unmodified base. Both arms get the same small fix (`patches/counter-keywords-in-a-fixed-order.patch`), because the unmodified engine differs from itself without it. The rule stays strict: one difference fails the set.
- **Screen fields** are now also left out of the undo lists that phase keeps while a cast or an activation is being paid for. They were always allowed to differ; the first check only looked for them on the objects.
- **Heuristic in the sampled worlds:** no longer panics in mode 1. It now plays on in the five games that broke off, in both arms.

Amended 2026-12-22 08:03, before the final round, because `tzgolk/base` moved to 14c2535128 (26 commits of card fixes, `2026-12-22-phase-merge-and-card-fixes`):
- **NEW:** `tzgolk/perf` merged with it (67ed02534a, no conflicts). **OLD:** 14c2535128 with the keyword-order fix. **Player:** main at 1da4c42 with the same hooks, both arms.
- **Card files:** a copy of the new base's (card-data.json sha256 3e14bbc2).
- **Games:** all newly played by OLD, because the card data changed. None of the earlier logs is used.
- **A fourth set, ORI:** 400 decks from the rooms of the card-fix check (nothing banned), and FDN's two nets carried over with `net_to_set.py --fill near`.
- **phase's own tests** (`code/phase_tests.sh`): the engine's unit tests of the touched modules, the integration tests of drafted cards, two filters of `phase-ai`. A test that fails or is missing on one side only counts against NEW.
- The rule stays: one difference fails the set. The timing isn't repeated on this base.

Amended 2026-12-22 08:50, before the final check ran. The first part of phase's tests on NEW (67ed02534a) ended with 6,061 passed and 2 failed:
- `debug_output_matches_bare_im_map`: the object list's debug text came in iteration order, not by id. Fixed in 6cb5a9701b.
- `offer_side_auto_payment_phase_accounting_has_exact_clone_ownership`: a performance counter also counted the source lists of the payment shortcut (13, expected 1). Fixed in 9da982dc5a.
- NEW for the final check is therefore 9da982dc5a. All tests of `phase-engine` and `phase-ai` run on it too (`code/phase_tests_full.sh`), except `game_state_stack_budget`, which overflows its stack on the old base.

Amended 2026-12-22 10:15, before the final check ran. The full test run on 9da982dc5a had 10 failures. Two (`tactical_gate`) also fail on the base. The other 8:
- **Old card data in the test worktree (3):** `canonical_name_is_a_fixed_point…`, `confirmed_misparse_default_schemes…`, `confirmed_misparse_full_export…`. Replaced by a copy of the base's.
- **`SharedRows` not registered (2):** `every_hand_written_debug_impl…`, `the_census_walk…`. The type compares by content; registered with a new test (67b16c33ba).
- **Copies saved (1):** `a_mana_cost_reaches_the_dry_run…` expected 12 copies of the state and found 0. The test now holds both cases (ac80c47e79).
- **Real extra work (1):** `a_generic_only_board…`, 17 board scans in place of 9. The payment preview gathered all sources before it asked whether it may be used. Fixed (ac80c47e79).
- **Moved write (1):** `cr733_authority_matrix…`. The write is back in the functions the list names (e07905c6aa).

These repairs touch engine code, so the check that had started on 9da982dc5a was stopped while compiling, without a result. NEW for the final check is 67b16c33ba, with results in `e149/check-last/`. The two test programs that hold the 8 tests run again first (`code/phase_tests_repairs.sh`).

## Results
The merged engine compiles (2026-12-22 00:50, 993 s, 15.0 GB at most, `results/crates-new.json`). 

**First check, 05:31 to 05:37: FAIL** (`results/check1-summary.txt`). A passed: 1,800 games with equal record files. B, C and D failed in five of the games, all DSK. In all five, the moves offered, the net's inputs and the scores were equal. States were dumped around each first split (`code/dumps.sh`, `code/jdiff.py`; 6 runs of each program per game):

| Games | Field that differs | Cause |
|---|---|---|
| DSK-1-5 #53 and #64, DSK-1-6 #26, DSK-0-5 #57 | order of "Flying" and "Lifelink" in one creature's `keywords`; all else equal | chance, in the old program too: keyword counters are read in a hash map's order. In 0.146 as well |
| DSK-0-1 #26 | `spell_cast_reversal`: the old program's undo lists also hold `has_mana_ability` and `mana_ability_index` of the creatures tapped for convoke; without these entries the lists are equal, and so is all else | commit a8696ef75f doesn't work these screen fields out |

Five of the 100 games with sampled worlds panicked in both programs: our `heuristic_bot` (`mtg/ai/src/play.rs`) looked up a candidate that isn't there when combat is declared one creature at a time. Read, not tested: arenas and training ask that bot in mode 0, so they don't reach it. Fixed on main with one line, which is safe: where the candidate is there, the bot chooses as before. Where it isn't, the bot panicked; now it skips the question of who starts, which a combat step never asks, and takes the move with the best score.

**Second check, 06:24 to 06:30: PASS** (`results/check2-summary.txt`), NEW at 66ad1631e7:

| Step | Games | Decisions | Result |
|---|---|---|---|
| A, self-play, all record files | 1,800 | 201,775 | equal |
| B, replays: moves, inputs, results | 3,600 | 1,576,055 | equal |
| C, payment shortcuts against the long way | 2,100 | 1,093,390 | equal |
| D, whole state and view, sampled worlds | 960 | 769,438 | equal |

The steps share games: 3,600 different ones were played, plus sampled worlds.

**Spells cancelled halfway** (phase then puts back what its undo list holds, so a stale screen field could come back):
- As they occur (`code/cancels.py`, `code/after_cancel.py`; 300 games of seed 1, mode 0): 15 cancels in 11 games. Of the 2,681 lists of moves, 908 inputs and 896 views after them, none differed. The state differed at two decisions, through the undo list explained above.
- Forced (`code/cancel.sh`; the first 40 games of 18 logs): on a copy, every half-paid spell with entries in its list was cancelled and the heuristic played up to 20 decisions on. 18 cancels, all in DSK, 11 with screen fields in OLD's list. All equal. A first run over all games was stopped by me, because one huge game took too long.

**Timing** (`results/timing-*`; NEW over OLD, start-up taken off, intervals over workloads because repeats are nearly equal; the main timing used the programs of the first check, search and threads those of the second):

| Work | Cycles | n |
|---|---|---|
| Self-play, mode 1 (rule 2) | 0.41 ± 0.13 | 4 |
| Self-play, mode 0 | 0.37 | 1 |
| Replays | 0.35 ± 0.03 | 4 |
| All of these | 0.38 ± 0.05 | 9 |
| Search-like work | 0.38 ± 0.02 | 4 |

Games per second on 10 threads (FDN, mode 1): 55.7 and 121.5, a factor of 2.18 ± 0.02 (6 seeds of 1,000 games). OLD against itself: 1.00 in cycles, 1.02 ± 0.03 in games per second. One FDN workload gained less (0.53): game 99 loops up to the cap of 6,000 decisions. Etali offers Joust Through Exile, and the net picks and cancels it over and over. One of 3,600 games does this.

**Profiles of both on 0.149** (`code/prof.py`, `code/hot.py`, `results/profile-old-new.txt`; without the looping game, NEW needs 37% of OLD's time). Points of OLD's time saved: pay 16.5, object map 12.7, keywords 6.9, type names 4.1, land mana 3.2, costs 3.0, undisplayed 2.8, turn ledgers 1.5, trigger sources 1.2, activations 1.2, spread over the rest 10.2. The guess of 38 was low: more of each hot spot went than I had assumed, two commits weren't in the sum, and the last 10 points weren't foreseen. OLD isn't slowed by the test: its engine differs from b0bbee8ebc only by the keyword fix, and the hooks take 0.0% of its samples.

**phase's own tests** (`results/phase-tests.txt`):

| Run | Commit | Result |
|---|---|---|
| Chosen tests (`code/phase_tests.sh`), 08:40 to 08:57 | 67ed02534a | `--lib` part: 6,061 passed, 2 failed (OLD 6,057, none). `integration_4` part 13 and `phase-ai` part 30 passed, like OLD |
| All tests of `phase-engine` and `phase-ai` (`code/phase_tests_full.sh`), 08:57 to 10:05 | 9da982dc5a | 10 failed: 2 that fail on the base too, 8 explained in the amendment of 10:15 |
| `--lib` and `integration_2` in full (`code/phase_tests_repairs.sh`), 10:11 to 10:28 | 67b16c33ba | 16,542 and 5,200 passed, none failed |

The other test programs didn't run again after the last repairs.

**Final check, 10:28 to 11:15 with both builds: PASS** (`results/check-last-summary.txt`), NEW at 67b16c33ba, OLD at 14c2535128 with the keyword-order fix, sets FDN, DSK, KTK, ORI:

| Step | Games | Decisions | Result |
|---|---|---|---|
| A, self-play, all record files | 2,400 | 258,761 | equal |
| B, replays: moves, inputs, results | 4,800 | 2,081,453 | equal |
| C, payment shortcuts against the long way | 2,800 | 1,453,017 | equal |
| D, whole state and view, sampled worlds | 1,280 | 1,000,982 | equal |

4,800 different games. No program ended with an error. Both sources were compared with their commits after the run. Speed wasn't timed on this base. Elapsed time of the replays in step B, start-up included and with other runs beside them: NEW 0.44 of OLD (geometric mean of 48 pairs, 0.36 to 0.70), a rough number.

**After the merge, 11:19 to 11:30** (`code/merge-rebuild.sh`; the user said yes at about 11:18). `tzgolk/base` fast-forwarded to 67b16c33ba, `play-undisplayed.patch` committed as a8cf1ac, programs rebuilt (6 min 8 s). All mtg-room and mtg-ai tests pass. Old programs against new, from the same player sources (the play session's uncommitted floor work included): rooms equal (heuristic and `phase:hard`), 200 of 200 net games equal (FDN, mode 1, no floor, seed 777). Processor time for those games 63.1 s and 34.1 s, one run each, start-up included, other work on the machine. The queue step ended with rc 1 because the script lacked `MTG_FORMAT` and called `mtg-play` instead of `mtg` for the net games; both are repaired in the script, and that part was run by hand.
A trap: `phase_commit` in a game log is read from the `phase.nosync` folder at run time, so the old programs' logs name 67b16c33ba too.

On the side:

**Our own code: a deck's cards kept between games** (`mtg/research/bridge2/patches/room-keep-deck-cards.patch`, `mtg/room` only). Measured, no gain visible, not landed; worth one more look only on a quiet machine. The coordinator built and ran it on 0.146 (`mtg-play13` against `mtg-play13-keep`; runs in `mtg/data.nosync/lab/perfws/keep/`):

| Question | Result |
|---|---|
| Same games? c08, 60 games, 5,147 decisions; steps-start, 60 games, 6,580 decisions | equal |
| Instructions, new over old (60 games, seeds 1 and 2, 3 repeats) | x0.999; two runs of the old build x0.998 |
| Cycles, new over old | x0.997, single runs from 0.80 to 1.09; two runs of the old build 0.96 to 1.01 |
| The same as the mean of the six pairs, with 95% interval (mine, from `speed.jsonl`) | instructions 1.000 ± 0.004, cycles 0.98 ± 0.13 |

I had expected 5% of the cycles. The noise is larger than that, so it can't be ruled out either. It was never part of the 38% to 45% above.

**Compile time, from this build** (details and decision in `2026-12-22-infra-compile-time`):
- The seven crates hold 239 MB of machine code. The engine crate has 138.7 MB, of which 69.2 MB is one copy of everything. The rest is repeats, mostly derived `clone`, comparisons and drop code: `Effect::clone` was compiled 313 times.
- At 16 code units the engine crate would hold about 77 MB. That is an estimate: function sizes of this build times the copies counted in a 16-unit release library.
- No part that can be left out safely reaches 10% of the engine's one-copy code. The parser and `analysis/` are reached during play, and cancelling a spell needs the state's JSON decoders.

## Verdict
**Yes: about 2.5 times as fast on one thread and 2.2 times on ten, with no game changed in the sets tested.** Both rules are met: A to D found no difference on the final commit, and self-play in mode 1 needs 0.41 ± 0.13 of the cycles (the rule asked for less than 0.95). The timing is from before the last base change and the last repairs. Not covered: other sets, four players, the PC.

## Next
- Done on 2026-12-22: merged into `tzgolk/base` with the keyword-order fix, and the player's change made.
- Before the next large run: time OLD and NEW once more on the merged base, and on the PC.
- The next place to look for speed is applying actions (48% of NEW's time).

## Sources
Report, with what each change should save and what is still open: `mtg/research/bridge2/08-engine.md`.
