---
id: 2026-09-07-tzolkin-mcts-vs-alphabeta
title: MCTS against the tuned alpha-beta (which search becomes primary)
area: tzolkin
kind: arena
status: done
started: 2026-09-07 10:53
ended: 2026-09-07 20:36
machine: mac
asked_by: user ("write a much more thorough heuristic function, then go and look for ways it can be improved: minimax with alpha-beta pruning, for example", c022ad4d 2026-09-07 13:44 UTC)
recorded: reconstructed (commits 913e629/b274bbe + search subagent transcripts aebf491f22, a93f06512b)
related: [2026-09-07-tzolkin-mcts-prior-edge-order, 2026-09-07-tzolkin-mcts-vs-greedy]
---

## Question
At matched work, is the factored MCTS (`mcts.rs`) stronger than the alpha-beta (`search.rs`)?
Along the way: what is the alpha-beta's own best configuration?

## Setup
- Recovered, verbatim:
  - `code/run.aebf.sh`, `code/sum.aebf.py`: first search agent.
  - `code/run_arena.sh`, `code/matrix1.sh`, `code/matrix2.sh`, `code/summ.py`: the resumed agent that measured +9.32.
  - Every arena/sprobe command in `code/arena-and-probe-commands.log`.
- Code: commit `913e629`. It touches `rs/src/mcts.rs`, `rs/src/search.rs`, `rs/src/record.rs`, `rs/src/bin/arena.rs` and `rs/src/bin/sprobe.rs`, and `rs/tests/search.rs` adds `a_width_one_opponent_makes_alpha_beta_inert`.
- Arena: `--mode solo`. The metric is rotation-block centred score (null 0, null win 25%). The block is the unit (4 games).
- Arms:
  - `mcts:2048` (then uniform prior) at 21.9 ms/turn.
  - `minimax:8:200::greedy:capw=25` at 19.8 ms/turn (matched on work, not clock).
- Alpha-beta sub-studies:
  - `cap_per_width` 25 against none.
  - Depth 4/8/12/16/40.
  - Horizon analysis of placements against the one-ply pick.

## Decision rule
None written. Implicitly, the stronger search at matched work becomes primary.

## Results
| comparison | centred | 95% CI | blocks |
|---|---|---|---|
| `mcts:2048` vs `minimax:8:200::greedy:capw=25` | **+9.32** | +6.09..+12.55 | 39 (156 games), win 0.404 |
| `capw=25` vs no cap (alpha-beta) | +3.24 | +0.35..+6.13 (p=0.022) | — (19.8 vs 95.3 ms/turn) |

- Depth is saturated: a depth-8 turn finishes in 95 of 200 ms, and depths 16 and 40 buy nothing.
- Alpha-beta is provably inert under a width-1 opponent model: 0.0 cutoffs per turn at depths 4, 8 and 12.
- Horizon hypothesis refuted. Placements are 8.8% of legal moves but 40.8% of the root beam and 51.9% of one-ply best picks, and deepening overturns the one-ply pick on 61% of positions.

Corrections in `b274bbe`, three readings of the same contest:

| reading | value | condition |
|---|---|---|
| first | +9.32 | loaded machine |
| second | +3.27 | before edge ordering |
| third | **+6.37** | +4.71..+8.02, 127 blk |

By user CPU, `mcts:2048` costs 2.398 s against the alpha-beta's 2.955 s, so MCTS wins on a 19% compute deficit, not at parity. Wall clock read 1.52x and 1.03x on consecutive runs.

## Verdict
MCTS is stronger: the direction survived three measurements and the size did not (+9.32 → +6.37). MCTS became the primary search and `search.rs` went into maintenance.

## Next
- Fixed on the way:
  - `minimax_label` ignored harness flags, so an arena printed the same name on both sides and cost a whole experiment.
  - Dirichlet noise is now gated on `Exploration`, so the TUI no longer noised MCTS.
- Standing rule from this: cost in user CPU, never wall clock.
- Later the deep MCTS beats `minimax:8:600000::greedy:capw=25` by +13.40 (v8). See [2026-09-08-tzolkin-mcts-deep-resweep-pmin](../2026-09-08-tzolkin-mcts-deep-resweep-pmin/README.md).
- Do not tune killer moves, PVS or aspiration windows for this alpha-beta: no cutoffs happen.

## Sources
- `git show 913e629` (2026-09-07 15:13) and `b274bbe` (20:36).
- Confidence: numbers as the commits report them. The run JSONLs were in a session scratchpad and are lost.
- Subagent transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-aebf491f225386f55.jsonl` (14:53-15:38 UTC) and `agent-a93f06512b13dfdf0.jsonl` (17:34-19:17 UTC). After this result the user said "Ok yeah let's switch to optimizing mcts for now" (main transcript, 18:41 UTC).
