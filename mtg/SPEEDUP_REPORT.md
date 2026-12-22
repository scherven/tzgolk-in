# Speedups: compiling and the rules engine

Night of 2026-12-21 to 22, on the Mac only. State: 06:20. **The engine part is not finished; the open numbers are marked OPEN.**

## Short answer

1. **Compiling: done.** All seven programs from nothing take **5.6 minutes instead of 40**. A change in our own code takes 10 seconds instead of 8.5 minutes. The games are the same, and play is about 2.5% slower. It is the default on main now.
2. **Rules engine: works, not ready to merge.** Speed: OPEN (timing runs until about 08:00). The first check found five games of thousands whose stored state differed. None of them is a rules difference. The repaired check is running: OPEN.
3. **Your decision, once both are in:** merge the faster engine, and with it a small fix for a random order inside phase.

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
- **OPEN:** the same check on the real project folder.

### What isn't worth cutting
No engine part that we could leave out reaches 10%. Coverage reports, interface views and deck checks are under 1% each. Loop analysis (5%) and the card-text parser are used during play. Saving and loading code is large (59% of the engine once repeats are gone), but phase undoes a cancelled spell through it.

### How to build now
- `cargo build --release` in `mtg/`; add `--bin mtg-play` or another name for one program.
- `--profile lto` is the old release build (about 2.5% faster in play, 40 minutes, only with `-j 2`).
- The PC gets the new default with its next code sync. Its first build after that starts from nothing.

## Rules engine

### Speed
OPEN. Before tonight: an estimate of about 40% less engine time, from profiles.

### Does it play the same?
First check, 05:31: self-play 1,800 of 1,800 games equal. Of the replays, five Duskmourn games differed in the stored state. In all five the offered moves, the net's inputs and the scores were equal.
- **Four: chance inside phase.** A creature with a flying and a lifelink counter gets the two keywords in random order. The old engine differs from itself there too. A two-place fix is ready.
- **One: ours.** One speedup skips two values that only a screen shows, and phase's undo list for a payment then lacks them. OPEN: whether a spell that is cancelled halfway leaves something stale.
- **A crash in our own code** came up on the way: our simple bot, when it declares attackers or blockers one creature at a time. From reading the code, training, matches and rooms never ask it to.

Second check with these points settled: OPEN.

## Records
`experiments/2026-12-22-infra-compile-time`, `experiments/2026-12-21-infra-engine-speedups`, `mtg/research/bridge2/08-engine.md`.
