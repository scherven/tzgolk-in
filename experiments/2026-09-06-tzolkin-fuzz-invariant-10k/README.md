---
id: 2026-09-06-tzolkin-fuzz-invariant-10k
title: Tzolk'in engine invariant fuzz, 10,000 seeded games
area: tzolkin
kind: test
status: done
started: 2026-09-06 21:44
ended: 2026-09-07 14:17
machine: mac
asked_by: agent (correctness gate for the Rust engine before any search or training was built on it)
recorded: reconstructed (from rs/fuzz-10k.log, rs/fuzz-progress.txt, rs/fuzz-failures.txt, rs/src/bin/fuzz.rs, rs/README.md, rs/docs/RETROSPECTIVE.md; no transcript)
related: [2026-09-07-tzolkin-gen-branching-factor]
---

## Question
Does the Rust Tzolk'in engine stay internally coherent over many complete games?
The check: play seeded games to the end with random legal moves and validate the whole state after every turn.
Everything later (search, self-play, the training data) depended on the engine being right, so this was the go/no-go gate for the engine.

## Setup
- Code: `rs/src/bin/fuzz.rs` (first committed in `944a06a`, 2026-09-07). It plays random legal moves, validates the state after every turn, and checkpoints progress to `fuzz-progress.txt`. Failures are appended to `fuzz-failures.txt` as they happen.
- Command: `cargo run --release --bin fuzz -- --games 10000` (from `rs/README.md`).
- Scale: 10,000 games, seeds 0..9999.
- A later short run left `fuzz-progress.txt` at `next_seed 200` (2026-09-07 14:17). It was probably a 200-game re-check after rules changes; its log was not kept.
- Baselines: none (pass/fail test).

## Decision rule
Any failure means an engine bug, which gets a named regression test before anything is built on top. This is implied by RETROSPECTIVE.md ("Invariant fuzz as the correctness gate"); no written rule from the time survives.

## Results
From `results/fuzz-10k.log` (2026-09-06 21:48):

| | |
|---|---|
| games completed / failed | **10,000 / 0** |
| wall time | 269.4 s (37 games/s) |
| mean game length | 26.0 days |
| final scores | -78..35 (random play) |
| opening branching | mean 271, max 1,361 |
| peak branching at any turn | 250,680 (seed 8007) |

`fuzz-failures.txt` is empty (last written 2026-09-07 00:46). `fuzz-progress.txt` reads `next_seed 200`.

## Verdict
Passed: 0 failures in 10,000 games. Two caveats:
- RETROSPECTIVE.md §6 quotes "10,000 games, 0 failures, 23 s". The surviving log says 269.4 s. The 23 s figure is probably from an earlier engine or a less loaded machine. Use the log.
- The fuzz checks invariants, not the rules themselves. The rules audits (`rs/RULES-AUDIT.md`, `9bfcb6e`) later found rules bugs that the fuzz could not see.

## Next
- The fuzz became the standing correctness gate, and RETROSPECTIVE.md calls it the highest value-per-line artefact in the project.
- The peak branching of 250,680 is the README figure that SEARCH.md §1 later showed was a floor ([2026-09-07-tzolkin-gen-branching-factor](../2026-09-07-tzolkin-gen-branching-factor/README.md)).
- Re-run it after any engine rules change. It is cheap.

## Sources
- `rs/fuzz-10k.log`, `rs/fuzz-progress.txt` and `rs/fuzz-failures.txt` are gitignored and untracked. The first two are copied into `results/`; the failures file is empty.
- `rs/src/bin/fuzz.rs`, `rs/README.md` (command and checklist), `rs/docs/RETROSPECTIVE.md` §§ "Invariant fuzz", 6.
- Confidence: the result numbers are certain (from the log). The engine commit the 10k run used is unknown: it predates the first commit, `944a06a`. The purpose of the 200-game run is inferred.
