---
id: 2026-12-22-infra-compile-time
title: Shorter compiles - what our MTG builds need, what they waste
area: infra
kind: test
status: done
started: 2026-12-22
ended: 2026-12-22
machine: mac
asked_by: user
recorded: live
related: [2026-12-16-infra-build-profile-iter, 2026-12-21-infra-engine-speedups]
---

## Question
"can we lowkey focus on the compilation first. it takes fucking forever. we don't need any of the web stuff, we have our own visualizer right? look for what we need, then pare it down, making sure it still works for our purposes. then work on speed" (user, 2026-12-22, about 00:34). Where do our builds spend their time, and what can go?

## Setup
- Known before: none of phase's web crates is in our build (`cargo tree`: engine, phase-ast, phase-parser, phase-ai, draft-core). In the release profile,
  thin link-time optimisation runs over the whole engine once per program, and we have seven. On 12-22 it took 30+ minutes for `mtg-play` alone on a busy Mac.
  About 80% of the machine code in `mtg-play` comes from derives (`Clone` 33%, `Deserialize` 22%, `Serialize` 11%; engine agent, from symbols).
- Settings: `code/compile_bench.py` builds the same sources (main at 39486d7 and phase b0bbee8ebc, in a copy) under eight settings, `-j 8`: cold, after a change in
  our code, after a change in the engine. Wall time, CPU, largest compiler process, swap. Steps 300 to 308 of the trainctl job `night`.
- Speed: `code/speed_bench.py`, 300 self-play games and 37 drafts per round on one thread, 3 rounds in turning order, cycles without start-up. The game logs must be equal.
- Sources: a separate step, branch `tzgolk/lean`: leave out engine parts we never reach, behind Cargo features that stay on by default.

## Decision rule
Written 2026-12-22 00:38, before any measurement here.
1. A setting becomes the default if its programs play the same games, need at most 3% more cycles per game than today's release build, and it cuts the cold build
   or the rebuild after an engine change by a quarter or more. Among those that pass, the one with the shortest rebuild after an engine change wins.
2. From 3% to 8% slower: only for development, with release kept for long training runs.
3. A source cut is kept if it saves 10% or more of the engine's compile CPU, all game checks of `engine_check.py` stay equal, and rooms, events, the viewer's
   files and `bot:phase` still work.

## Results
- Baseline by the engine agent (perf branch e7c298832d, `iter`, `-j 4`, clean folder, 00:34 to 00:50, other work beside it): 993 s wall. Engine crate 897 s wall,
  2,207 s CPU, **15.0 GB at its peak**; more than 80% of its time is generating machine code. phase-parser 235 s, phase-ai 290 s, phase-ast 171 s (4.4 GB),
  mtg-ai 165 s, mtg-room 175 s, linking `mtg-play` 12 s.
- Why there is so much machine code (engine agent, symbols of NEW, all seven crates): 238.6 MB compiled, 77.0 MB if every function were compiled once.
  `Effect::clone` (29 KB) is compiled 313 times, `GameState::clone` 111 times; the linker drops only 44 MB as unused. Derived code is marked `#[inline]`, so every code
  unit that uses it gets its own copy. In the engine crate `GameState::clone` has 52 copies with 256 units and 9 in a release build with 16 units (not a clean comparison).
- So three settings were added before any timing had finished: `units16`, `units32`, `units16-share` (with `-Zshare-generics=y`). `ast-s` and `inline50` were dropped unrun.
- Source cuts (engine agent, from NEW's symbols, nothing compiled; machine code stands in for compile CPU). No feature that could safely go reaches the 10% of rule 3:
  `coverage.rs` and `gap_analysis.rs` 0.8%, interface views 0.7%, `deck_validation.rs` 0.5%. `analysis/` (5.4%) and the card-text parser are reached during play, so they stay.
  Serde is 40.7 of the engine's 69.2 MB (one copy each), but cancelling a spell sends the game state through JSON, so most of it is needed. Rewriting that would save
  at most 23% and make phase merges harder: not recommended. `Clone` without `#[inline]`: 3% to 5% once there are 16 units.
- Estimate for 16 units, not measured: engine machine code 139 MB to about 77 MB (-44%), nearly all of it from clones, comparisons and drop code.
- Correction: the engine's serde code has almost no extra copies; the 238.6 to 77.0 MB comparison above overstates the repeats there (name matching).
- `iter` (01:13 to 01:25): cold 504 s wall, 3,635 s CPU, 6.6 GB; after a change in our code 11 s; after a change in the engine 159 s.
- `release` with `-j 8` was stopped after 340 s at 12.1 GB of swap, before any program was linked. It gets a second try with `-j 4`, cold only, after the other settings.
  Changes to the plan at 02:27, with only `iter` measured: since release then has fewer jobs, the quarter in rule 1 is judged on CPU seconds, not wall time.
  Dropped for time (the other session's tests share the queue): `nodebug`, `opt2`, `noincr`, and the early speed comparison. The sources are frozen now.
- `units16` (02:30 to 02:40; also no debug info and `-Zthreads=8`): cold 376 s wall, 2,232 s CPU, 7.3 GB; our change 10.5 s; engine change **194 s, 753 s CPU, 9.3 GB**.
  Against `iter`: cold -25% wall and -39% CPU, but the engine change is 22% slower. `mtg-play` is 208 MB instead of 354 MB. One build each.
- All builds, one each (wall s / CPU s / largest compiler process; then rebuild after our change / after an engine change, wall s):

  | Setting | Cold | Our change | Engine change |
  |---|---|---|---|
  | release, `-j 2` | 2,414 / 4,896 / 9.2 GB | - | - |
  | iter, `-j 8` | 504 / 3,635 / 6.6 GB | 11 | 159 |
  | threads (256 units, no debug info, `-Zthreads=8`) | 410 / 3,200 / 6.9 GB | 11 | 146 |
  | units32 | 338 / 2,338 / 6.2 GB | 10 | 171 |
  | units16 | 376 / 2,232 / 7.3 GB | 10 | 194 |
  | units16-share (`-Zshare-generics=y`) | **279 / 1,550** / 8.7 GB | 7 | 172 |

  Release was stopped for swap with `-j 8` and with `-j 4`; only `-j 2` fits beside what else runs on this Mac. So its wall time is not a like-for-like number, its CPU is.
- 03:55, before any speed was measured: `units32-share` and `units256-share` added, since sharing helped most.
- `units32-share`: cold 270 s / 1,690 s CPU / 8.4 GB, our change 7 s, engine change 148 s. `units256-share`: 313 s / 2,396 s / 6.1 GB, 8 s, **136 s**.
- The speed comparison (step 309) failed at once: the copied sources had no `mtg/data` beside them. It runs again as step 311a, without `units16` and `units32`, which
  their shared versions beat. So the choice in step 310 was made without speeds: `units256-share` is taken for the engine check only.
- Speed (step 305a, 3 rounds, cycles against release; every variant played the same games as release in all rounds):

  | Setting | Play | Drafts |
  |---|---|---|
  | iter | 1.057 | 1.002 |
  | threads | 1.051 | 1.019 |
  | units16-share | 1.108 | 1.071 |
  | units32-share | 1.122 | 1.100 |
  | units256-share | 1.129 | 1.101 |

  So shared generic code costs 11% to 13% in play, and none of these passes rule 1. `units16` and `units32` had been left out on the wrong guess that sharing beats them.
- 05:32, added before their speeds were known: speeds of `units16` and `units32`, and `nolto` (today's release profile, only without link-time optimisation), then the choice
  by the rules again. The engine timing runs with that choice instead of the shared one, since sharing changes how clones are called, and clones are what the speedups avoid.
- Second speed comparison (step 305c3, rounds 3 to 5, same games in all; play / drafts, cycles against release): `threads` 1.042 / 1.016 over all six rounds, `units16` 1.008 / 1.011,
  **`units32` 1.025 / 1.021**, `nolto` 1.034 / 1.016 (cold 538 s, 2,048 CPU s, 6.4 GB with `-j 4`). `units32` by round: 0.997, 1.035, 1.047, and 5.2% more instructions, so
  its true cost lies between about 0% and 5%. Rule 1 passes `units16` and `units32`; `units32` rebuilds faster after an engine change (171 s against 194 s), so it wins.
- Rooms (`code/room_check.py`, release against `units32`, one room each with `heuristic`/`random` and `phase:hard`/`heuristic`, `--trace` on): every line equal except clock times and
  a debug text (`t.waiting`) that also differs between two runs of the same program; all replays exact.
- 06:04: `units32` made the default in `mtg/Cargo.toml` (`release` and `iter`), the old release build kept as `lto`. Step 305e builds it in the real folder and repeats the room check.
- Step 305e, 06:51: the new default in `mtg/target.nosync`: 382 s wall, 2,349 s user CPU, from nothing, with speed tests beside it. Room check against the old release build: equal.
- On the side, the engine speedups with `speed_bench.py` (rounds 6 and 7): new/old cycles 0.43 and 0.39, instructions 0.37 and 0.36, equal logs. The logs of round 6 differ between
  `units32` and both engine builds: the engine check's copy of our sources is from before 55f1759 (30 new rules tokens), most likely the cause, since that is the only input that differs.

## Verdict
Done, `units32` without link-time optimisation is the default for `release` and `iter`. Our seven programs build in 5.6 to 6.4 minutes instead of 40 (CPU -52%), our own changes in 10 s,
engine changes in 2.8 minutes. Same games; 2.5% more cycles in play (0% to 5% by round). `-Zshare-generics` compiles faster still but costs 11% to 13% of play speed. No source cut inside
phase reaches 10%.


## Next
- For a training run of days, `codegen-units = 16` may pay (play 1.008 against 1.025, rebuild after an engine change 194 s against 171 s). Measure with more rounds first.
- Not tried: `opt-level = 2`, no incremental with 64 units, Windows.

## Sources
Raw data: `mtg/data.nosync/lab/compile/{steps,speed}.jsonl` (copies in `results/`). Report: `mtg/SPEEDUP_REPORT.md`.
