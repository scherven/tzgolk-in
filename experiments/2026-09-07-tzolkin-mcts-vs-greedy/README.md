---
id: 2026-09-07-tzolkin-mcts-vs-greedy
title: Is MCTS stronger than one-ply greedy at all? (uniform vs one-ply prior)
area: tzolkin
kind: arena
status: done
started: 2026-09-07 23:40
ended: 2026-09-08 00:09
machine: mac
asked_by: user ("so what can we now do to make mcts better? Is it now scoring the same as greedy?", c022ad4d 2026-09-08 03:39 UTC)
recorded: reconstructed (commits 3fe213e/ee938c3 + main session transcript c022ad4d lines 1927-2111)
related: [2026-09-07-tzolkin-mcts-prior-edge-order, 2026-09-07-tzolkin-mcts-vs-alphabeta]
---

## Question
Does `mcts:2048` beat the stateless one-ply greedy agent `heuristic:full`, and by how much?
Every earlier number had been MCTS against itself or against the alpha-beta.
A second question: how much of the margin is the prior?

## Setup
- Recovered: the launch command, verbatim, in `code/vs_greedy-launch.sh`. It ran 400 games per arm, `--concurrency 3`, from `target/release/arena`, not a pinned copy. The quality race's arena summary is in `results/quality-vs-greedy-summary.txt` (+11.122, CI +8.883..+13.360, win 0.403, mean score 27.07 vs 12.25).
- Code: the binary at `41e9d70` (quality prior shipped) and its predecessor with the uniform prior.
- Arena: solo, `--baseline heuristic:full`, 100 blocks each, same seeds and baseline.
- Arms: `mcts:2048` with the uniform prior (old default) and with the one-ply prior at `prior_temp=1`.

## Decision rule
None written.

## Results
| MCTS prior | vs `heuristic:full` | 95% CI | blocks | win (null 0.250) |
|---|---|---|---|---|
| uniform (old default) | +4.15 | +2.22..+6.08 | 100 | 0.279 (p < 0.0001) |
| one-ply, `prior_temp=1` | **+11.12** | +8.88..+13.36 | 100 | **0.403** |

## Verdict
- MCTS beats greedy, and the one-ply prior nearly triples the margin.
- This corroborates the +8.84 measured against a different baseline ([2026-09-07-tzolkin-mcts-prior-edge-order](../2026-09-07-tzolkin-mcts-prior-edge-order/README.md)).
- The +11.12 went stale within an hour: `94d85f3` re-priced the evaluator under both sides, and the same spec then measured about +3.5 against `heuristic:full` (OVERNIGHT.md champion table, 01:10).

## Next
- The bare `mcts:2048` became the reigning champion.
- Lesson: a margin over greedy moves whenever `eval.rs` moves, because the evaluator is both greedy's policy and MCTS's prior and leaf. Re-measure on the shipping evaluator. This repeated in [2026-09-08-tzolkin-mcts-w9-headline-ridge-top](../2026-09-08-tzolkin-mcts-w9-headline-ridge-top/README.md).

## Sources
- `git show 3fe213e ee938c3`.
- `rs/docs/OVERNIGHT.md` § "The prior is worth more than everything else measured so far" and § "Open".
- Confidence: high for the numbers as logged. The raw JSONL is lost.
- Main transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl` lines 1908 (user), 1927 (launch, 2026-09-08 03:40 UTC), 2111 (result).
