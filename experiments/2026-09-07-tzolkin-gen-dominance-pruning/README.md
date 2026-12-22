---
id: 2026-09-07-tzolkin-gen-dominance-pruning
title: Tzolk'in move generation, Pareto-dominance pruning of redundant options
area: tzolkin
kind: test
status: done
started: 2026-09-07
ended: 2026-09-07 15:12
machine: mac
asked_by: user ("start an agent on reducing the move space in later turns.", c022ad4d 2026-09-07 14:27 UTC)
recorded: reconstructed (commits cdfe4e5/6a99f2f + move-space subagent transcripts ae5edbaa12, abce782158, a073304543, a3b37155c3)
related: [2026-09-06-tzolkin-gen-branching-factor, 2026-09-08-tzolkin-gen-throughput]
---

## Question
How much width do the soundness-preserving pruning rules remove, and is any redundancy left after them?
- Rule 1: keep only the Pareto front of the wealth vector within a group of identical non-wealth effects.
- Rule 2: deduplicate Tikal double-builds by the position reached.

## Setup
- Recovered: every `movestats`/`PRUNE` command the move-space agents ran, verbatim, in `code/movestats-commands.log`.
- Code: commit `cdfe4e5`.
  - `rs/src/options.rs`: `dominated_dedup` over (corn, wood, stone, gold, points), plus the `options::PRUNE` 0/1/2 switch.
  - `rs/src/spaces/tikal.rs`: `build_two`.
  - `rs/src/bin/movestats.rs`: prices all levels back to back in one run.
- Skulls are deliberately not a wealth axis: `take_skulls` caps against a shared bank.
- Tests: `6a99f2f`, `rs/tests/rules.rs`. These include `no_two_options_at_a_space_reach_the_same_position`, `no_option_is_a_strictly_poorer_twin` and `a_double_build_is_offered_once_per_pair`. Each was verified to fail with `PRUNE` turned down.
- Inputs: identical positions at each `PRUNE` level. The position count is not recorded.

## Decision rule
None set. The rules were kept only if provably sound (nothing in the rules pays for holding less) and pinned by tests.

## Results
Level 0 (no pruning) → level 2:

| metric | level 0 | level 2 |
|---|---|---|
| median turn branching | 426 | **326** |
| p99 turn branching | 121,065 | **66,392** |
| `legal_moves` p99 time | 2,106 ms | **1,043 ms** |
| options per worker (Take node width), p99 | 396 | **157** |

- Residual redundancy over 33,183 worker-options: 0.0% reach a duplicate position, and 99.0% are Pareto-undominated. The remaining 1% is the mandatory `skip`.
- Also fixed: `movestats` had read quantiles off unsorted vectors, so every earlier number from it was meaningless.

## Verdict
The pruning roughly halves the tail at the p99 and leaves essentially no redundancy, while preserving the answer (tests pinned).

## Next
- The dedup's own cost later turned out to be ~3/4 of generation time. That led to [2026-09-08-tzolkin-gen-throughput](../2026-09-08-tzolkin-gen-throughput/README.md).
- Do not add skulls as a wealth axis.
- Do not trust `movestats` numbers from before `cdfe4e5`.

## Sources
- Commit messages of `cdfe4e5` (2026-09-07 15:12) and `6a99f2f` (15:13).
- Confidence: numbers as reported in the commit. The position set and sample size are not recorded.
- Subagent transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae5edbaa12*.jsonl`, `agent-abce782158*.jsonl`, `agent-a073304543*.jsonl`, `agent-a3b37155c3*.jsonl`.
