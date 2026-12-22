---
id: 2026-12-21-infra-engine-speedups
title: Making phase (the Magic engine) faster without changing a game
area: infra
kind: test
status: running
started: 2026-12-21 18:20
ended:
machine: both
asked_by: user
recorded: live
related: [2026-12-21-infra-selfplay-runner-speedups, 2026-12-21-mtg-play-steps, 2026-12-16-infra-build-profile-iter, 2026-12-21-mtg-next-bridge-phase0]
---

## Question
"is it possible to speed up any more parts of the process?" (user, 2026-12-21, as quoted in `2026-12-21-infra-selfplay-runner-speedups`). Self-play and search spend nearly all their time inside phase: 41% listing legal plays and 42% applying actions, against 3% for the net. Can phase be made faster without changing any game? If so, every later run, search and test gets more games from the same machine.

## Setup
- **Code:** phase at 996879e820 (0.146.0). Ten commits on branch `tzgolk/perf` (HEAD 7d0f60c181), worktree `mtg/phase-wt.nosync/perf`, one per change, never pushed. Player: commit 9d5e774.
- **Old arm:** that player on the unmodified engine, with my measuring hooks (`code/harness-old.patch`). On the Mac: `mtg/data.nosync/lab/perfws/bin/base-harness`, and without hooks `lab/bin/mtg-play11`.
- **New arm:** the same player and hooks on the changed engine (`code/harness-new.patch`). The player calls `apply_ai_action_proposal_undisplayed`, a one-line change.
- **Build:** profile `iter` with its standard settings for both arms (opt-level 3, no link-time optimisation, 256 code units, incremental files). Two compiles of the changed engine on the Mac, with incremental files off, were stopped by my watchdog at 10 GB (after 219 s) and at 14 GB (after 1,167 s). The changed engine passed the type check there, but no binary of it exists yet. Both arms are now to be built on the PC.
- **Checks:** `mtg/tools/engine_check.py`, on the PC. Steps A to D ask whether play is identical, step E times it. Its header has the steps, the build commands, and the 39 input files with their SHA-1s (384 MB; `--pack` gathers them).
- **Data:** self-play and logged games of FDN, DSK and KTK, with the c08 nets (mode 0) and the `steps` nets (mode 1: combat one creature at a time). About 3,700 logged games.
- **Control, on the Mac:** the old engine against itself. 1,800 self-play games (18 runs of 100) and the fingerprints of 1,701 replays (184 of them with sampled worlds) were all equal. Cycles of two runs differed by a factor of 0.88 to 1.06, instructions by 0.995 to 1.004.
- **Scratch scripts:** in `code/`: profile readers (`rest*.py`, `tree.py`, `split.py`, `names.py`, `replays.py`), the commit stack (`stack.py`, `commit_stack.py`), the hooks' making (`port_hooks3.py`, `port.py`, `portable.py`), the Mac's drivers (`identity.py`, `hashes.py`, `build.sh`, `guard.py`).

## Decision rule
Written 2026-12-21 21:32, before any changed engine had been built.
1. **Identical play.** Same seeds must give equal record files, every logged game must replay to its result, and at every decision the legal moves, the net's inputs, the whole state and the seat's view must be equal. Only the fields a screen reads may differ. One difference means the set is not offered: find the change by bisection, then repair or drop it.
2. **Gain.** Offer the set for merging if the 95% interval of cycles per game, new over old, lies below 0.95 for self-play in mode 1, which is how tonight's run trains.
3. **Per change.** A change whose hot spots shrink by less than 1% of the old engine's time is named as small, and the coordinator decides whether to keep it.
4. **Build options** (profile-guided optimisation, `target-cpu=native`) are measured and reported only. Worth proposing from 5% fewer cycles on top.

What was known by then: a profile of the unmodified engine, and from it a guess of 38% to 45% less time.

Amended 2026-12-21 22:20, still before any changed engine had run: Windows counts no cycles, so on the PC rule 2 uses CPU seconds, with the same limit of 0.95.

## Results


## Verdict


## Next


## Sources
Report, with what each change should save and what is still open: `mtg/research/bridge2/08-engine.md`.
