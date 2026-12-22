# 08. Making the rules engine faster without changing a game

2026-12-22, 11:16. Engine: phase 0.149 with the card fixes of 22 December (`tzgolk/base`, 14c2535128). The changes are on branch `tzgolk/perf` (67b16c33ba), worktree `mtg/phase-wt.nosync/perf`. Nothing is merged or pushed.

## Short answer

**The changed engine plays the same games about 2.5 times as fast.** In self-play with combat one creature at a time, a game takes 0.41 ± 0.13 of the processor cycles it took before (four sets of 100 games). The rule set beforehand asked for less than 0.95.

- **Same games:** no difference in 4,800 self-play games and their replays (2.1 million decisions), in FDN, DSK, KTK and ORI. In 1,280 games the whole state was compared at every decision as well.
- **Two decisions for you:** the merge itself, and a small fix to phase that the comparison needed. See "Decisions".
- **Open:** the speed wasn't measured again after the card fixes of 22 December, and nothing was built on the PC.

## Speed

New engine divided by old, start-up left out. Smaller is better. The interval is 95%, over different workloads. Repeats of one workload differ by about 1%. Timed on phase 0.149 before the card fixes of 22 December (b0bbee8ebc), and not repeated after them.

| Work | Cycles, new / old | Measured on |
|---|---|---|
| **Self-play, combat one creature at a time** (the deciding number) | **0.41 ± 0.13** | 4 workloads of 100 games: FDN twice, DSK, KTK |
| Self-play, combat from phase's list | 0.37 (one workload, so no interval) | 100 games, FDN |
| Replaying logged games | 0.35 ± 0.03 | 4 logs of 100 games |
| Work as in search: sampled worlds, 20 decisions each | 0.38 ± 0.02 | 4 logs, 40 games each |

| On 10 threads | Old | New | Factor |
|---|---|---|---|
| Self-play, FDN, combat one creature at a time | 55.7 games per second | 121.5 | **2.18 ± 0.02** (6 seeds of 1,000 games) |

- **On 10 threads the gain is smaller** than on one (2.2 instead of about 2.5 times). I didn't look into the reason. The 2.2 is the number to plan with on this Mac.

- **Why the interval for combat one creature at a time is wide:** one of its four workloads gained less (0.53; the others 0.34 to 0.38). It holds a game that goes round in a loop for 5,581 of its 6,000 decisions. See "Seen on the way".
- **Memory:** the same (0.84 GB in both).
- The programs were built with the setting `units32` (32 code units, no link-time optimisation), which is now the default on main.

### Why the gain is larger than my estimate

I had expected 38% less time. Both engines were profiled in the same way on 0.149 (3 sets, 40 seconds each, about 83,000 samples per engine). Without the game that loops, the new engine takes 37% of the old one's time, so 63 points are gone:

| Part | Expected | Saved |
|---|---|---|
| The eight commits in my sum | 38 | 45.8 |
| The two I had left out of it (creature type names, land mana) | up to 4.7 | 7.3 |
| Spread over the rest of the engine | not expected | 10.2 |

- I had guessed that more of each hot spot would remain.
- The last 10 points belong to no single commit. My guess is the flat object list, because nearly all engine code reads through it. Not tested.
- **The old engine isn't slowed by the test:** its source differs from phase's only by the keyword fix, my measuring hooks take 0.0% of its time, and the coordinator found that a plain build costs about as much.

## What was checked

Checks A to D ran on the engine as it is now. The two rows about cancelled spells come from the version before the merge with the card fixes, on FDN, DSK and KTK.

| Check | Result |
|---|---|
| A. Self-play with the same seeds, all record files | equal: 2,400 games, 258,761 decisions |
| B. The old engine's games replayed: moves offered, the net's inputs, results | equal: 4,800 games, 2,081,453 decisions |
| C. The payment shortcuts against paying the long way | equal: 2,800 games, 1,453,017 decisions |
| D. The whole state and what the seat sees, plus sampled worlds as in search | equal: 1,280 games, 1,000,982 decisions |
| Spells cancelled halfway, as they occur | equal: 15 cancels in 11 of 300 games, and all 2,681 lists of moves after them |
| Spells cancelled halfway, forced on a copy, then up to 20 more decisions | equal: 18 cancels in 720 games. A small sample |
| phase's own tests | Final commit: `phase-engine --lib` 16,542 passed and `integration_2` 5,200 passed, none failed. The other programs ran before the last repairs (9da982dc5a): only two `tactical_gate` tests failed, and they fail on the base too |

"Equal" leaves out eight fields per card, and one per player, that only a screen reads. The new engine doesn't work these out for the AI player. The rooms still do.

**Sets:** FDN, DSK, KTK and ORI. ORI was played with FDN's nets carried over, because it has none of its own. Other sets and games with four players were not played. The four checks share games: A to D cover 4,800 different ones.

**Left out of phase's tests:** `game_state_stack_budget`, which overflows its stack on the base too.

### The first check failed, and why

It found differences in five games, all DSK. None was a difference in the rules.

- **Four games, chance:** a creature with a flying counter and a lifelink counter got the two keywords in an order that changes from run to run. The old engine differs from itself in the same way. I sorted them, in both engines, for the second check.
- **One game, my change:** while a spell is being paid for, phase keeps a list of what to put back if it is cancelled. The old engine's list also held two of the screen fields. The check now leaves them out there too.
- **Also repaired:** our simple rule-based player crashed in five sampled worlds, in both engines. It is a fault in our own code, fixed on main (733c09d). By reading, training, arenas and rooms never reach it.

These three changes to the check were written into the record before the second run, which passed A to D (3,600 games). So the "old" engine since then is phase plus the keyword fix. Then the base moved to 14c2535128, and the final check in the table above ran on that.

### What phase's own tests found

Running all tests of the engine and its AI turned up five faults in my commits. From reading the code, none changed a game. All are repaired, and the final check ran after the repairs.

| Fault | Repair |
|---|---|
| The payment shortcut gathered all mana sources before asking whether it may be used. When it may not, that work was wasted | It asks first (ac80c47e79) |
| The object list's debug text came in play order, not by id | By id again (6cb5a9701b) |
| A performance counter also counted the shortcut's own source lists | Counted apart (9da982dc5a) |
| The new list type for this turn's records wasn't registered for the comparison that detects loops | It compares by content, like the plain list. Registered, with a test (67b16c33ba) |
| A write of the prompt had moved into a function that phase's list of allowed writers doesn't name | Moved back (e07905c6aa) |

One test expected 12 copies of the state and found none, which is the saving I wanted. It now checks both cases: no copy when the plan can answer, 12 when it can't.

## Decisions

1. **Merge `tzgolk/perf` into `tzgolk/base`?** I recommend it. It changes 29 files (2,306 lines added, 604 removed), so future updates from phase will need a little more merging by hand. In the move to 0.149, 12 of the 165 changed functions had also changed upstream. The card fixes of 22 December merged without a conflict.
2. **Take the keyword fix?** It is part of the branch, and also a patch of its own: `patches/counter-keywords-in-a-fixed-order.patch`. I recommend it. Without it, the same seed can give two different states. I know of no effect on play, but I haven't checked every place that reads that list.

Our player needs one changed line to get the full gain (`patches/play-undisplayed.patch`).

## The ten changes

Points of the old engine's time in self-play with combat one creature at a time. A moment that belongs to two hot spots is counted once. None is under the 1% that I was to report as small.

| Commit | What it does | Expected | Saved |
|---|---|---|---|
| 9108e042f6 | Answers "can this be paid?" from the payment plan. Before, it paid on a copy of the game | 14 | 16.5 |
| 3076ab5cd3 | Keeps the game's objects in flat lists instead of a tree, in the same order. Remembers each card's hidden form for the other seat's view | 14 | 12.7 |
| dd841e97cb | Uses a card's printed keywords when nothing changes them (cards outside the battlefield) | 7 | 6.9 |
| 06179ac7ce | Shares one list of creature type names between all copies of the state | up to 2.7 | 4.1 |
| 7d0f60c181 | Reads a plain land's mana straight off its ability | up to 2 | 3.2 |
| 8b22becc63 | Doesn't try an ability on a copy when its mana can't be found | 2 | 3.0 |
| a8696ef75f | Skips what only a screen shows | 3 | 2.8 |
| a529aaebcb | Shares the rows of this turn's records between copies | 2 | 1.5 |
| 93c4a9af7f | Describes a trigger's source only when one of its triggers can match | 1 | 1.2 |
| c7d4d3b3b7 | Lists a permanent's abilities without copying the skipped ones | 1 | 1.2 |
| | Spread over the rest | | 10.2 |

These are shares of a profile, not separate measurements of each commit.

Seven more commits: the keyword fix (66ad1631e7), a unit test (678ea7e4f7), and the five repairs after phase's tests (see above).

## What costs most now

Shares of the new engine's own time, from the same profile. They overlap.

| Cost | Share |
|---|---|
| Applying actions | 48%, of which passing priority 19% |
| Listing the legal plays | 30% |
| Collecting triggers | 11% |
| The seat's view | 11% |
| Continuous effects (layers) | 10% |
| Freeing copies of the state | 6% |
| Making them | 4% |

The next target is applying actions. One call through a run of forced passes would be a first step. I haven't estimated it on the new profile.

## What is open

- **Speed on the new base:** the timing above is from before the card fixes and before the last repairs. The final check's replays took 0.44 of the old engine's time (48 pairs, 0.36 to 0.70), but that is a rough number: elapsed time, start-up included, with other runs beside it.
- **Permanents that care about being tapped:** in 0.149, tapping a permanent can change other cards. The payment shortcut steps aside while such a card is in play. No card I know of could show a fault there, so the games can't prove it. A unit test shows that the shortcut does step aside for such a card.
- **A search limit in phase:** 0.149 has a new search for costs that untap something, with a limit on its work. My changes could shift the moment it is reached. 22 cards have such a cost, none in FDN, DSK or KTK. I didn't look it up for ORI.
- **The PC:** nothing was built or timed there.
- **Build options:** profile-guided optimisation and `target-cpu=native` were not measured.

## Our own code: measured, no gain visible, not landed

`patches/room-keep-deck-cards.patch` keeps a deck's cards between games. On 0.146: same games, instructions 1.000 ± 0.004, cycles 0.98 ± 0.13 (six pairs). A saving of a few percent could hide in that noise.

## Seen on the way

- **A loop in play:** in one of the second check's 3,600 games, the net is offered Joust Through Exile for free (from Etali, Primal Storm), picks it, cancels at the choice of a target, and is offered it again, until the game is cut off at 6,000 decisions. Not changed: a repair would change games.
- The old engine can't replay game 68 of `lab/sp-c08/c000/games-01.bin.zst` (seen on 0.146). I don't know why.
- The player stops a game after 5 seconds of real time (`MTG_MAX_GAME_SECS`), so load and engine speed can change which games finish. The check used 1,000 seconds. With the faster engine fewer games should be cut off, so training data can shift slightly.

## Where things are

- Record, with the rule set before any result and all changes to it: `experiments/2026-12-21-infra-engine-speedups/`. Scripts are in its `code/`.
- Check: `mtg/tools/engine_check.py`. Its results: `mtg/data.nosync/lab/perfws/e149/check-last/summary.txt` (the second check: `e149/check2/summary.txt`). phase's tests: `e149/tests/`. Timing: `e149/timing/summary.txt` and `e149/check2/extra.json`. Profiles: `e149/prof/`.
- How to run it on the PC: in the header of `engine_check.py`.
