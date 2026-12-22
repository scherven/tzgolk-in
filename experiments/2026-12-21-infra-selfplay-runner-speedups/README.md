---
id: 2026-12-21-infra-selfplay-runner-speedups
title: Shared self-play runner speed-ups — legal-only logits, AVX2+FMA kernel, one shared queue of games
area: infra
kind: test
status: done
started: 2026-12-21 17:30
ended: 2026-12-21 19:16
machine: mac
asked_by: user
recorded: reconstructed (commit messages d07e206 and ddbf39b; session transcript c33f5133 2026-12-21)
related: [2026-12-09-selfplay-toy-game-agnostic, 2026-12-21-infra-compute-options, 2026-12-16-infra-machine-bench]
---

## Question
"is it possible to speed up any more parts of the process?" (user, 2026-12-21, opening the "double limits … go crazy style" session). For the shared `selfplay/` layer, three questions:
1. Does the net waste work computing all 2,360 policy logits when only a few actions are legal?
2. Can the portable kernel the PC runs on (Windows) use AVX2/FMA without a special build?
3. Do threads finish their share of games at different times (static split), and how much do lanes per thread cost?

## Setup
- Measurement method: the Mac was oversubscribed (load 30–60, swap nearly full), so speed was measured as `/usr/bin/time -l` instructions and cycles, side by side with an A/A control, not wall time.
- **Lanes:** `mtg-play` (build "mtg-play7"), 40 games, 1 thread, seed 5, lanes 1 / 8 / 64.
- **Thread imbalance:** max/mean work per thread in the existing static split (`setups.iter().skip(t).step_by(threads)`), read from expert-collect runs.
- **Code changes:**
  - `d07e206`: policy logits only for legal ids (`dot`); `portable_gemm` rewritten with a run-time-detected AVX2+FMA kernel (`mod avx2`), else a plain kernel; unit test `gemm_matches_the_definition`.
  - `ddbf39b`:
    - `Pool<G>`, a shared queue: busy threads hand waiting games and then games in progress to idle ones;
    - a `Watch` guard so a panicking thread can't hang the others;
    - its own random streams per lane and per search root, mixed from (seed, deal, tag);
    - lanes cut to `ceil(games / (4·threads))`;
    - `Game::mover` so search no longer clones a game to ask who moves.
- **Correctness checks:**
  - `cargo test` of selfplay (2 chance, 1 gemm) and the toy game's contract tests on the new runner;
  - the gemm test as x86 code under Rosetta with AVX2 advertised: `ROSETTA_ADVERTISE_AVX=1 cargo +nightly-2026-04-19-x86_64-apple-darwin test --lib --target-dir <repo>/mtg/data.nosync/lab/target-selfplay-x86 gemm` in `selfplay/`.

## Decision rule
None set. The implicit rule was to keep a change if outputs stay correct (parity, contract tests, replay) and instructions per decision don't rise.

## Results
- **Lanes 1 / 8 / 64** (40 games, 1 thread):

  | Lanes | Instructions | Cycles | Recorded decisions |
  |---|---|---|---|
  | 1 | 62.7G | 42.6G | 3,220 |
  | 8 | 63.1G | 44.3G | 3,087 |
  | 64 | 65.8G | 47.2G | 3,429 |

  That is about 19.3M instructions and 13.5M cycles per recorded decision. Lanes cost about 4%; start-up is negligible.
- **Thread imbalance:** the max/mean work split across threads was **1.18–1.44**. The estimated saving from a shared queue is about 25% of expert-collect wall time. This is an estimate; the wall-time gain after `ddbf39b` was not measured in the recovered record.
- **Net cost:** about 1.8M multiply-adds per decision (estimate). Profile of the running MTG search: net 7.3% against `issue` 44% and `apply_index` 42%, so the net is not the bottleneck and a 2–4× bigger net looks affordable with legal-only logits and AVX2.
- **Correctness:**
  - selfplay unit tests 3/3; toy contract tests 3/3 on the new runner;
  - the AVX2 gemm test passed under Rosetta (exit code 0);
  - "Checked against the plain definition, also as x86 code under Rosetta" (`d07e206`).
- **Side effect:** results no longer depend on the number of threads or lanes, but a given seed now samples different games than before `ddbf39b`. Old seeds don't reproduce old games.

## Verdict
The changes are correct and committed. The speed gain on the PC (AVX2) and from the shared queue is still unmeasured on a quiet machine: only the imbalance (up to 1.44×) and instruction counts are measured. Most per-decision cost is in the MTG engine (phase), not in `selfplay/`; that work is in the MTG records of the same session.

## Next
- Measure collect wall time before/after `ddbf39b` on the PC (16 threads) or a quiet Mac, and the AVX2 kernel on the PC itself.
- Seeds from before `ddbf39b` can't be compared game-for-game with seeds after it. Rerun baselines.
- This session (`c33f5133`) was still running when this was written and may add a live record.

## Sources
- Commit messages `d07e206` and `ddbf39b` (2026-12-21 19:16) (certain).
- Transcript `c33f5133-be31-4c27-a4d8-88f3b7b7589e.jsonl` (2026-12-21): the user's opening message and the "checks run" table in its compaction summaries (lanes, imbalance, tests, x86 command) (certain for the numbers quoted; the raw tool outputs weren't re-read).
- Times are local (UTC−5); `started` is approximate.
