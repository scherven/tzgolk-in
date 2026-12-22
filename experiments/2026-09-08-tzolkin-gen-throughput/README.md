---
id: 2026-09-08-tzolkin-gen-throughput
title: Move-generation throughput (dominated_dedup rework), answer-preserving
area: tzolkin
kind: test
status: done
started: 2026-09-08 00:00
ended: 2026-09-08 09:36
machine: mac
asked_by: user (overnight brief: "Run whatever long-lasting experiments you want; try all of the above tweaks to mcts, and whatever other agents suggest", c022ad4d 2026-09-08 03:49 UTC); agent chose generation throughput
recorded: reconstructed (rs/docs/FINDINGS-generation.md, commit 48c39bd + generation subagent transcript a4ed4fe3d8833e5fe)
related: [2026-09-07-tzolkin-gen-dominance-pruning, 2026-09-08-tzolkin-mcts-cpuct-budget-ridge]
---

## Question
How much faster can move generation get without changing a single generated list, and what is that worth to the whole MCTS search?
The output has to stay bit-identical in sequence, because the `TREE_EDGE` index space is that order.

## Setup
- Recovered, verbatim: `code/bench.sh`, `code/bench.py` (the interleaved round-robin timer), `code/arenabench.py` (the 1.317x end-to-end race), `code/selftime.py` (profile self-time summariser) and the `dominated_dedup` drafts `code/new_dd.rs`, `code/new_dd2.rs`, `code/v7_dd.rs`. Every GENBENCH/bench/movestats/sample command is in `code/bench-commands.log`.
- Code: baseline `41e9d70`. The shipped result landed in `48c39bd` (`rs/src/options.rs`, `rs/src/moves.rs`, `rs/src/spaces/*`, `rs/src/bin/movestats.rs`).
- Harness: `GENBENCH=1 REPS=120 DESCENTS=4 CAT=1 /usr/bin/time ./target/release/movestats 24 heuristic:32`.
  - 24 games give 2,380 positions and 12,813 Take nodes.
  - 227,065 edges, regenerated 27.2M times.
- `GENBENCH check` gives an order-sensitive digest. It must stay `cfw=54076aa3b8879166`.
- Timing: pinned binaries `ms_v0..ms_v13`, interleaved four rounds round-robin by `<scratch>/gen/bench.py`, median user CPU. The machine was shared (load average up to 499).
- End to end: `GAMES=32 SPEC=mcts:2048:heuristic:quality THREADS=8 arenabench.py 3 arena_v0 arena_v6`.

## Decision rule
- A variant lands only if `GENBENCH check` is identical and `cargo test --release` is green.
- Never compare variants across rounds; interleave them.

## Results
| # | change | median user CPU | vs `41e9d70` |
|---|---|---|---|
| v0 | baseline | 23.73 s | 1.00x |
| v1 | `dominated_dedup` on a precomputed key | 15.64 s | 1.51x |
| v3 | + unstable `dedup` sort | 15.26 s | 1.56x |
| v4 | + packed-`u32` `Choice` compare | 16.16 s | **worse** |
| v6 | v3 + skip inner dominance pass | 12.89 s | 1.84x |
| v8 | `Effects` inline capacity 16 | 12.22 s | 1.92x (not landed) |
| v9/v10 | stack-array path / sweep-compact split | 12.67 / 12.87 s | **worse** |
| **v13 (shipped)** | v7 shape | **12.55 s** | **1.87x**; net of fixed overhead 22.78 → 11.85 s = **1.92x** |

- Baseline profile: about three quarters of generation was `dominated_dedup` and its comparisons; building the options was under 10%.
- End to end: `arena_v0` 41.16 s against `arena_v6` 31.26 s user, so **1.317x on the whole MCTS search**. That implies generation was 53% of MCTS runtime.
- Checksum identical throughout. 174 tests passed.

## Verdict
- Generation is 1.9x faster with identical output, and the whole search is 1.317x faster.
- At a fixed simulation budget that is worth zero strength by construction. Converted into simulations at the then-assumed +1.01 per doubling, it was estimated at about +0.40 centred. That estimate is unconfirmed, and the assumed rate was later shown not to replicate at `cp=2.0`.

## Next
- Not landed: `Effects` capacity 16 (+2.8%). It widens `Choice` from 40 to 72 bytes, so it was left for the `effect.rs`/`mcts.rs` owner.
- Do not retry (comments in the code say so):
  - the packed compare;
  - the stack path for short lists;
  - the sweep/compact split.
- At `cp=0.02` the profile changed: the descent (`Mcts::simulate`) dominates, not generation. See [2026-09-08-tzolkin-mcts-cpuct-budget-ridge](../2026-09-08-tzolkin-mcts-cpuct-budget-ridge/README.md) (04:52 profile).

## Sources
- `rs/docs/FINDINGS-generation.md` (all sections, 1–8).
- `git show 48c39bd` (landed with the TUI refactor commit).
- Confidence: high for timings and checksums as logged. The `bench.py`/`arenabench.py` harness scripts are lost (session scratchpad).
- Subagent transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a4ed4fe3d8833e5fe.jsonl` (2026-09-08 04:01-06:55 UTC).
