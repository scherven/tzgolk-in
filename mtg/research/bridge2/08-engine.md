# 08. Making the rules engine faster without changing a game

2026-12-21, 22:30. Engine: phase at 996879e820 (0.146.0). Branch `tzgolk/perf` (HEAD 7d0f60c181), worktree `mtg/phase-wt.nosync/perf`, never pushed.

## Short answer

**Ten changes are written. They should cut the engine's CPU time by about 40%, so about 1.6 times as many games per hour. That is an estimate from profiles. The changed engine has not been run once, so neither its speed nor identical play is shown.**

- **Why not:** I stopped both compiles on the Mac because of memory (at 10 and 14 GB), and the Mac is closed for builds now. The changed engine did pass the compiler's type check.
- **Next step:** build the old and the new engine on the PC and run `mtg/tools/engine_check.py`. It says PASS or FAIL for identical play, then times both. Its header has every command.
- **Don't merge before it passes.** If play differs anywhere, find the commit, then repair or drop it.

## The ten changes

The shares are of the unmodified engine's time in self-play with combat one creature at a time (120 games, 13,836 profile samples, so at most ±0.6 points of sampling error). How much of a hot spot really goes away is my judgement, and that is the larger uncertainty. Savings overlap, so they don't add up.

| Commit | What it does | Hot spot today | Should save |
|---|---|---|---|
| 9108e042f6 | Answers "can this be paid?" from the payment plan. Before, it paid on a copy of the game | 18.5% | 14% |
| 3076ab5cd3 | Keeps the game's objects in flat lists instead of a tree, in the same order. Remembers each card's hidden form for the other seat's view | 14.5% | 14% |
| dd841e97cb | Uses a card's printed keywords when nothing changes them (cards outside the battlefield) | 8.0% | 7% |
| a8696ef75f | Adds `apply_ai_action_proposal_undisplayed`, which skips what only a screen shows | 3.1% | 3% |
| 06179ac7ce | Shares one list of creature type names between all copies of the state | 2.7% | up to 2.7% |
| 8b22becc63 | Doesn't try an ability on a copy when its mana can't be found | 3.2% | 2% |
| 7d0f60c181 | Reads a plain land's mana straight off its ability | about 2% | up to 2% |
| a529aaebcb | Shares the rows of this turn's records between copies | 2.1% | 2% |
| 93c4a9af7f | Describes a trigger's source only when one of its triggers can match | 2.3% | 1% |
| c7d4d3b3b7 | Lists a permanent's abilities without copying the skipped ones | 1.3% | 1% |
| **Together**, without 06179ac7ce and 7d0f60c181 | | | **38%** |

- The same sum for replayed games is 40% (167 games of c08) and 44% (82 games with combat one creature at a time).
- a8696ef75f only helps with a one-line change in our player: `patches/play-undisplayed.patch`.
- Size: 26 files, 2,120 lines added and 546 removed, all in `crates/engine`. The object map (660 added) and the payment plan (441 added) are the largest. They can collide with phase's own changes at a later sync.

## What was checked

| Check | Result |
|---|---|
| The changed engine and the crates on top of it pass the type check | yes, no errors |
| The new object map keeps the old order: 180 random runs of 3,000 steps against the old one | equal (an earlier version of the file) |
| The method raises no false alarm: old engine against itself, 1,800 self-play games and 1,701 replays | equal |
| The method sees a single changed value | yes, in every file and field I tried |
| Platform-specific code in the ten commits | none found |
| **Identical play of the changed engine** | **not checked** |
| **phase's own tests for the touched files** | **not run** |
| **Speed** | **not measured** |

## What costs most after this

Shares of the time that should be left, same profile, same caution. They overlap.

| Cost | Share | What could be done |
|---|---|---|
| Applying actions | 47% | Forced passes are 19%. One call through a run of forced windows would save about 2.5% of today's time |
| Listing the legal plays | 19% | |
| Starting a game | 13% | 8 of the 13 points look up the deck's cards again. `patches/room-keep-deck-cards.patch` avoids that |
| Copying the whole state | 11% | Nearly half is the copy kept for undoing a refused action |
| Building the seat's view | up to 10% | Give the net its inputs without a filtered copy |
| Collecting triggers | 8% | |
| Continuous effects (layers) | 8% | |

phase's combat proposals and block checks take under 0.1% in combat one creature at a time. Nothing to gain there.

## Compile memory

| Settings | Stopped at | After |
|---|---|---|
| 6 front-end threads, no incremental files | 10.0 GB | 219 s |
| 4 front-end threads, no incremental files | 14.0 GB | 1,167 s |

I had left out the incremental files to save memory. By my reading of the compiler that was a mistake: without them it keeps the engine's 256 code units in memory until all are ready. The standard settings weren't tried. My guess for them is 8 to 10 GB.

## Build options

Neither profile-guided optimisation nor `target-cpu=native` was measured. Profile-guided optimisation needs no installation here: Xcode's `llvm-profdata` can't read this compiler's profiles, but `/opt/homebrew/opt/llvm@23/bin/llvm-profdata` can. A tiny program went through all its steps.

## Which types reach the allocator's slow path

None through their alignment: the engine has no type with a raised alignment (`repr(align)`). The `mimalloc` crate (0.1.52) sends every request through `mi_malloc_aligned`. By my reading, its slow path takes requests over 1,024 bytes that don't fit a power-of-two block, and any request when the page's free list is empty. It holds about 2% of today's time. Nothing was changed there.

## Seen on the way

- The unmodified engine can't replay game 68 of `lab/sp-c08/c000/games-01.bin.zst` ("over before action 38"). I don't know why.
- In 300 DSK games on the unmodified engine, the player noted 248 refusals of the same action: unlocking the right door of Funeral Room.
- The player stops a game after 5 seconds of real time (`MTG_MAX_GAME_SECS`). So load, and engine speed, can change which games finish. The check sets the limit to 1,000 seconds.

## Where things are

- Record, with the rule set before any result: `experiments/2026-12-21-infra-engine-speedups/`. Hooks and scratch scripts are in its `code/` (the estimates come from `split.py` and `names.py`).
- Check: `mtg/tools/engine_check.py`.
