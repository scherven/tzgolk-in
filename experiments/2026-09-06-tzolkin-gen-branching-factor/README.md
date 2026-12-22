---
id: 2026-09-06-tzolkin-gen-branching-factor
title: Tzolk'in branching factor, flat vs factored (the numbers the search design rests on)
area: tzolkin
kind: probe
status: done
started: 2026-09-06 22:10
ended: 2026-09-06 22:30
machine: mac
asked_by: agent (the search design, a flat or a factored action space, hinged on how wide nodes really are)
recorded: reconstructed (rs/docs/SEARCH.md §1 + search-design subagent transcript c4bd7590/subagents/agent-a143972e5db09fc5b, 2026-09-07 02:10-02:30 UTC)
related: [2026-09-06-tzolkin-fuzz-invariant-10k, 2026-09-07-tzolkin-gen-dominance-pruning]
---

## Question
How wide are Tzolk'in decision nodes under realistic play, and how much does factoring a turn into sub-decisions help?
- Flat option: one node per whole turn.
- Factored option: Beg / Mode / PlaceTarget / PickWorker / Take nodes.

This decided the tree design for MCTS and the network's policy head.

## Setup
- Recovered: the scratch `probe` crate that took these measurements, verbatim: `code/Cargo.toml` and `code/main.rs` (final), plus four earlier versions `main.v1..v4.rs`. All invocations are in `code/probe-commands.log`.
- Code: a mid-audit copy of the working tree, with one line patched so it compiled. Nothing in `rs/` was touched. It was driven by `stats.rs` and the sampled rollout policy (`sample_legal_move`). The measuring code is not separately committed; `rs/src/bin/stats.rs` (in `944a06a`) is the nearest committed tool.
- Inputs:
  - 60 games (~5,810 turns) per driver for the flat comparison.
  - 150 games (14,564 turns) for the long flat run.
  - 400 games (38,844 turns) for the factored widths.
- Arms: the `stats.rs` modulo pick (`moves[seed % len]`) against `sample_legal_move` (better play).
- Caveat recorded in the doc: the snapshot lacked rules A5, A6, A8, A9, B5 and C1. Each of those widens nodes, so these numbers are a floor.

## Decision rule
None set. This was a design measurement.

## Results
Flat branching per turn (SEARCH.md §1.1):

| driver | p50 | p90 | p99 | max |
|---|---|---|---|---|
| `stats.rs` modulo pick | 42 | 241 | 1,484 | 204,373 |
| `sample_legal_move` | **129** | **520** | **11,925** | **978,885** |
| 150-game sampled run (mean 1,286) | 128 | 519 | 10,884 | **1,916,438** |

- Flat `legal_moves` costs 8.08 ms per turn.
- The worst node would take 480 MB if materialised (264 B per `Move`).

Factored widths over 400 games (§1.2):

| node | mean | p50 | p90 | p99 | max |
|---|---|---|---|---|---|
| widest sub-decision in a turn | 17.4 | 7 | 20 | 225 | 8,959 |
| `Take` (`choices_for_worker`) | 11.0 | 1 | 15 | 192 | 8,959 |
| `PickWorker` | 2.4 | 2 | 4 | 5 | 7 |
| sub-decisions per turn | 7.3 | 8 | 8 | 12 | 14 |

- The widest node shrinks 214x (1,916,438 → 8,959).
- Generating every `choices_for_worker` a turn could need costs 0.0026 ms, about 3,100x cheaper than flat enumeration.

Residual tail (§1.3):
- It sits inside single-space generators: the Tikal/Uxmal mirrors (p99 ~300) and Tikal build-two.
- It does not come from the pay-down dimension. Splitting `Take` into space then choice still leaves a max of 7,355.
- A top-K cap at K=32 leaves 94% of `Take` nodes untouched.

## Verdict
- Branching depends on play quality: better play means wider nodes, so the README's 250,680 understates what a strong agent will face.
- Factoring into sub-decisions removes 99.5% of the worst-case width, at the price of about 8 evaluations per turn.
- A later correction in the doc: the 7/10 gear sizes this snapshot was taken under had been reverted, so the numbers stand for the live layout.

## Next
- Adopted: the one-node-per-sub-decision tree (SEARCH.md §2.4–2.7, `src/tree.rs`, `src/phase.rs`).
- Led to dominance pruning ([2026-09-07-tzolkin-gen-dominance-pruning](../2026-09-07-tzolkin-gen-dominance-pruning/README.md)) and to MCTS width controls (`max_edges`/`widen_cap`). Those controls were later measured exactly inert.
- Do not size anything against the README's flat max.

## Sources
- `rs/docs/SEARCH.md` §1.1–1.3 (in the first commit, `944a06a`, 2026-09-07 10:10).
- `rs/docs/RETROSPECTIVE.md` §6 ("Flat vs factored worst-case node ~1.9M → ~9,000").
- Confidence: high for the numbers (they were written by the measuring agent). The probe code is recovered in `code/`.
- Subagent transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl` (the 'Design the search half' agent). Times are UTC, so the study ran on the evening of 2026-09-06 EDT.
