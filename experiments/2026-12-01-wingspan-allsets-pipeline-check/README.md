---
id: 2026-12-01-wingspan-allsets-pipeline-check
title: All-set crash hunt and pipeline check before training (smoke runs, determinized fuzz)
area: wingspan
kind: test
status: done
started: 2026-12-01
ended: 2026-12-01
machine: mac
asked_by: agent
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-all4-run]
---

<!-- wingspan-backfill -->

## Question

Before a run with every set: do self-play, determinized search, export and Rust/PyTorch parity work for all expansions and the six promo packs? Self-play had been hitting decisions with no legal step ("cannot sample empty range") in ~5% of all-set games.

## Setup

- `mcts:30:rollout` self-play on `--sets all` (encoder v6) at 2–5 players, `mcts:100:rollout` at 4p, determinized fuzz (`src/bin/fuzz.rs`, `--det 10`). Smoke runs per expansion (Americas encoder v5, Asia v3, core+european+oceania v2).
- Code: the engine and `examples/`/`src/bin/fuzz.rs` of 2026-12-01; exact commit unknown (the crash fixes landed in the engine commits of that day).

## Decision rule

none set: any failure gets fixed before the run.

## Results

From `wingspan/TRAINING.md` §5:
- Bugs found: Bonelli's Eagle family paying [rodent] with cards ignored Rock Ptarmigan's tokens; a free (game-end, drawn) Southern Cassowary checked a normal play's food cost. The determinized fuzz also found Mountain Quail's refill ordered after its egg choice, and Magenta Petrel's pending card leaking to (and lost by) other seats' determinizations.
- After the fixes: 13,200 all-set self-play games, no failure (`mcts:30:rollout`: 8,000 at 4p and 1,500 each at 2p/3p/5p; `mcts:100:rollout`: 700 at 4p). Determinized fuzz: 4,500 games, ~874,000 playouts, nothing found.
- Export and Rust/PyTorch parity: 2.3e-7 / 3.1e-7. A two-generation ladder loop ran end to end with every set.
- Throughput: `mcts:30:rollout` ~8,650 games/h on 4 threads (593 decisions/game).

## Verdict

Passed after the fixes; the all-set pipeline was considered sound.

## Next

Cleared the way for `all4`. The engine itself is not this record's subject; see `wingspan/STATUS.md` for engine reviews.

## Sources

- `wingspan/TRAINING.md` §5 (committed). The numbers are certain. Which commits hold the individual fixes was not traced.

