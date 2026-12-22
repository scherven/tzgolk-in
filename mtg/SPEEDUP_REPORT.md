# Speedups: compiling and the rules engine

Night of 2026-12-21 to 22, on the Mac only. State: 11:35. Both parts are done. The faster engine was merged on your OK and our programs are rebuilt with it. The exact timings were taken before the card fixes and not repeated.

## Short answer

1. **Compiling: done.** All seven programs from nothing take **5.6 minutes instead of 40**. A change in our own code takes 10 seconds instead of 8.5 minutes. The games are the same, and play is about 2.5% slower. It is the default on main now.
2. **Rules engine: about 2.2 times the games per hour** on the Mac with 10 threads (122 games per second instead of 56). Counted in processor time it needs 38% of the old engine (95% interval 33% to 43%); we had expected 60%. In a check of 3,600 different games, and again in 4,800 with the card fixes in, it played like the old one, move for move; what the check leaves out is listed below. (Earlier versions of this report said 8,460 and 11,280; that counted games again for each part of the check.)
3. **Merged at 11:19**, with a small fix for a random order inside phase. The rebuilt programs pass our tests and play the same rooms and the same 200 network games as the ones before.

## Compiling

### What was slow
- **Not the web parts.** They were never in our builds: of phase's 18 packages we compile five (engine, card parser, card types, AI, drafts).
- **Our release setting optimised the whole engine again for every program**, and we have seven.
- **The engine was cut into too many pieces.** Our quick setting used 256. Small generated functions, such as copying a card effect, are compiled again in every piece that uses them: that one 313 times. About 80% of the machine code was generated code of this kind.

### What was tried
One build per row, on the busy Mac. Speed is the cycles per game against the old release build, from 3 to 6 rounds of 300 games and 37 drafts. Every setting played the same games.

| Setting | From nothing | Processor time | After an engine change | After our change | Play | Drafts |
|---|---|---|---|---|---|---|
| Old release build | 40 min, 2 jobs* | 82 min | not timed | 8.5 min (Dec 16) | 1.000 | 1.000 |
| Old quick build (`iter`) | 8.4 min | 61 min | 2.7 min | 11 s | 1.057 | 1.002 |
| The same, no debug info, parallel compiler | 6.8 min | 53 min | 2.4 min | 11 s | 1.042 | 1.016 |
| Release without the repeated optimising | 9.0 min, 4 jobs | 34 min | not timed | not timed | 1.034 | 1.016 |
| 16 pieces | 6.3 min | 37 min | 3.2 min | 10 s | 1.008 | 1.011 |
| **32 pieces: the new default** | **5.6 min** | 39 min | 2.8 min | 10 s | 1.025 | 1.021 |
| 16 pieces, shared code | 4.7 min | 26 min | 2.9 min | 7 s | 1.108 | 1.071 |
| 32 pieces, shared code | 4.5 min | 28 min | 2.5 min | 7 s | 1.122 | 1.100 |
| 256 pieces, shared code | 5.2 min | 40 min | 2.3 min | 8 s | 1.129 | 1.101 |

\* With 8 and with 4 jobs the old release build ran out of memory, so its wall time isn't like for like. Its processor time is: the new default needs 52% less.

- **The choice follows the rule written before measuring:** same games, at most 3% slower, at least a quarter less compiling, then the shortest rebuild after an engine change.
- **It is close:** by round, play came out between 0% and 5% slower. 16 pieces plays slightly faster and rebuilds slightly slower. For a training run of several days, 16 pieces may be the better pick; that is one number in `mtg/Cargo.toml`.
- **Sharing code compiles fastest, but plays 11% to 13% slower.** Not used.

### Does everything still work?
- **Equal to the old build:** self-play and draft logs; rooms with the simple bots and with phase's AI; replays; the logs our visualizer reads (all but clock times and one debug text whose order is random in every build).
- **Not tried:** opening such a log in the visualizer, Windows.
- **In the real project folder** the new default built everything in 6.4 minutes (06:51, with other tests beside it), and the rooms were equal again.

### What isn't worth cutting
No engine part that we could leave out reaches 10%. Coverage reports, interface views and deck checks are under 1% each. Loop analysis (5%) and the card-text parser are used during play. Saving and loading code is large (59% of the engine once repeats are gone), but phase undoes a cancelled spell through it.

### How to build now
- `cargo build --release` in `mtg/`; add `--bin mtg-play` or another name for one program.
- `--profile lto` is the old release build (about 2.5% faster in play, 40 minutes, only with `-j 2`).
- The PC gets the new default with its next code sync. Its first build after that starts from nothing.

## Rules engine

### Speed
Old and new engine with the same build setting, one thread, alternating old, new, old; new against old, with 95% intervals:

| Work | Processor time | Cycles | Pairs |
|---|---|---|---|
| Replaying logged games | 0.354 ± 0.014 | 0.354 ± 0.014 | 8 |
| Self-play, attackers and blockers one at a time | 0.411 ± 0.066 | 0.408 ± 0.064 | 8 |
| Self-play, whole attacks at once | 0.376 ± 0.014 | 0.373 ± 0.008 | 2 |
| **All** | **0.382 ± 0.029** | **0.380 ± 0.028** | 18 |
| Old against itself | 1.001 ± 0.007 | 1.001 ± 0.006 | 18 |

- **The ± in this table is too narrow,** because it counts repeats of the same workload as new evidence. Counted by workload it is 0.38 ± 0.05 over all nine, and 0.41 ± 0.13 for the four with attackers one at a time. One of those holds a game that loops up to the limit of 6,000 decisions, where the new engine gains less.
- **Checked a second way,** with my own speed test and our final play net: 300 games took 19 to 20 s of processor time instead of 47 to 48, the same games. That includes the net's own work.
- **Why so much better than the 40% we expected:** the gain is real, the estimate was too careful. Both engines were profiled the same way on the new version, and nothing slows the old one down artificially. In points of the old engine's time (63 saved, without the looping game):

  | Part | Expected | Saved |
  |---|---|---|
  | The eight speedups in the estimate | 38 | 46 |
  | Two more (creature type names, land mana), left out of the estimate | up to 5 | 7 |
  | Spread over the rest of the engine; probably the flat object lists, not tested | 0 | 10 |

  The biggest are "can this be paid?" (16.5), the flat object lists (12.7) and printed keywords (6.9). None is so small that it should be dropped.
- **What costs most now:** carrying out actions 48%, listing the possible plays 30%, then triggers, the hidden-card view and continuous effects at about 10% each (they overlap).
- **What it means for training:** playing the games takes a bit less than half the time. The update on the graphics card stays as it is, so the whole gains less.
- **Search:** 0.38 ± 0.02 (four workloads), so about 2.6 times as many looks ahead in the same time.
- **Whole program on 10 threads,** the closest to training: **122 games per second instead of 56, 2.18 ± 0.02 times as many** (FDN, attackers and blockers one at a time, net included, six pairs of 1,000 games). Old against itself: 1.02 ± 0.03.

### Does it play the same?
First check, 05:31: self-play 1,800 of 1,800 games equal. Of the replays, five Duskmourn games differed in the stored state. In all five the offered moves, the net's inputs and the scores were equal.
- **Four: chance inside phase.** A creature with a flying and a lifelink counter gets the two keywords in random order. The old engine differs from itself there too. A two-place fix is ready.
- **One: ours.** One speedup skips two values that only a screen shows, and phase's undo list for a payment then lacks them. It leaves nothing stale when a spell is cancelled halfway: 15 cancels in logged games and 18 forced ones ended equal. That is a small sample.
- **A crash in our own code** came up on the way: our simple bot, when it declares attackers or blockers one creature at a time. From reading the code, training, matches and rooms never ask it to. Fixed on main.

**Second check, 06:30: everything equal.** 1,800 games of self-play, 3,600 replays, 2,100 games with the mana shortcuts against the long way, 960 games with the whole state and view. Both engines had the fix for the random order, and the check ignores the two screen values inside undo lists.

**With the card fixes (from 07:30).** `tzgolk/base` moved to 14c2535128, and the faster engine was combined with it.
- **Phase's own tests found faults that our check of games had not:** two in a first selection, five more in the full engine and AI tests on 9da982dc5a. By reading, none could have changed a game: a debug printout, a counter, an unregistered type (two tests), a test that expected the copies we save, mana sources gathered for nothing, and a write in moved code. Three more failures came from old card data in the test folder. All are repaired.
- **After the repairs (67b16c33ba):** the two test programs that held the last eight failures pass whole, 21,742 tests. The other test programs were not run again; before the repairs their only failures were two in phase's AI that the old engine has as well. One test, `game_state_stack_budget`, is left out because it crashes on the old engine too.
- **Check for identical games on 67b16c33ba: PASS**, with FDN, DSK, KTK and ORI: 2,400 games of self-play, 4,800 replayed, 2,800 with the payment shortcuts against the long way, 1,280 with the whole state. The parts share games: 4,800 different ones, 2.1 million decisions. ORI was played with FDN's nets. Phase's own AI as an opponent, drafts, games with four players and other sets are not covered.

**After the merge (11:19 to 11:30).** `tzgolk/base` is at 67b16c33ba, our player uses the call that skips what only a screen reads (a8cf1ac), and the programs are rebuilt in 6.1 minutes. Old and new programs: rooms with the simple bot and with phase's AI equal, 200 of 200 network games equal. Those 200 games took 34 s of processor time instead of 63 s, start-up included and with other work on the machine, so a rough number. The old programs are kept in `mtg/target.nosync/before-engine-merge`.

## Measured or estimated?
- **Measured:** all build times (one build each), all speeds, equal games.
- **Not tested:** that the flat lists explain the last 10 points; how much faster a whole training run gets; anything on the PC.

## Records
`experiments/2026-12-22-infra-compile-time`, `experiments/2026-12-21-infra-engine-speedups`, `mtg/research/bridge2/08-engine.md`.
