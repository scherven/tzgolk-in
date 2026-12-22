---
id: 2026-09-07-tzolkin-mcts-prior-edge-order
title: MCTS prior source, prior_temp and edge ordering ("the prior is the axis")
area: tzolkin
kind: arena
status: done
started: 2026-09-07 14:42
ended: 2026-09-08 00:01
machine: mac
asked_by: user ("why are we trimming at all? Let's maximize quality here - i want to see it at its best possible.", c022ad4d 2026-09-07 19:35 UTC)
recorded: reconstructed (commits f0e8101/b274bbe/41e9d70 + MCTS subagent transcripts a606164441, acd4a7d1c7, a1be8a5217)
related: [2026-09-07-tzolkin-mcts-vs-alphabeta, 2026-09-07-tzolkin-mcts-vs-greedy, 2026-09-08-tzolkin-mcts-v6-shallow-sweep]
---

## Question
1. Was the hard edge truncation at wide nodes deleting good moves?
2. What should order the edges?
3. Is a real (one-ply) prior worth its cost, and at what `prior_temp`?
4. Is the simulation budget really worthless?

## Setup
- Recovered, verbatim, under `code/<agent-id>/`: `an.py`, `paired.py`, `nametest.rs`, `names.rs`. Every arena/sprobe/time command is in `code/arena-and-probe-commands.log`.
- Code:
  - `f0e8101`: `Priors`, `EdgeOrder`, `Gradient`, and the spec flags `ord=` `nocap` `wcap=` `k=` `priors=` `wc=` `wa=`. `examples/nametest.rs` checks that every flag reaches the printed name.
  - `b274bbe`: the `quality` preset (`Priors::OnePly` at `prior_temp=1`) and the 8-byte transposition digest.
  - `41e9d70`: ships `quality` as the default.
  - All in `rs/src/mcts.rs` and `rs/src/record.rs`.
- Probe: `bin/sprobe` over 446 wide nodes for ordering regret.
- Arena: solo mode, rotation-block centred score.
- Arms:
  - `quality` against `mcts:2048` (old defaults).
  - A `prior_temp` sweep: 0.5, 1, 2, 4.
  - Budget: `mcts:2048` against `mcts:128` (uniform prior), and 8x with `quality`.
  - `nocap`, and gradient ordering.
- Cost: `/usr/bin/time` user CPU, one spec per process, four alternated runs (repeat to 3%).

## Decision rule
None written. Ship what beats the default with an interval clear of zero, at acceptable CPU.

## Results
Edge ordering (`f0e8101`, 446 wide nodes holding 52.8% of edge mass):

| ordering key | mean regret below best kept edge | best edge excluded | cost/edge |
|---|---|---|---|
| generation order (shipped, accidental) | 0.747 | **55.6%** | — |
| `Gradient` | 0.057 | 7.8% | 16.0 ns |
| one-ply probe | 0 | 0% | 123.0 ns |

`b274bbe` corrected this: the 55.6% "deletion" was the opening `max_edges` window, which delays an edge by a few visits rather than deleting it.

Arena (`b274bbe`):

| contrast | centred | 95% CI | blocks |
|---|---|---|---|
| **`quality` vs `mcts:2048` (old defaults), equal sims** | **+8.84** | +7.24..+10.44 | 202 |
| `quality` at 0.83x the CPU | +7.68 | — | — |
| `quality` vs `minimax:8:600000::greedy:capw=25` | +7.73 | win 0.408 | — |

`prior_temp` sweep: 0.5 → +6.42, **1.0 → +8.84**, 2.0 → +5.56, 4.0 (shipped) → +1.01.

| other contrast | centred | 95% CI | blocks |
|---|---|---|---|
| budget, uniform prior: `mcts:2048` vs `mcts:128` (16x) | -1.08 | upper bound < +0.64 | — |
| budget with `quality`, 8x | +3.04 | +1.46..+4.62 | — |
| gradient ordering | +0.67 | -0.22..+1.56 | 452 pooled |
| `nocap` | +0.15 | -1.47..+1.77 | — |

- The cap fires on 0.039% of 2,713,782 expansions and drops 0.309% of edge mass.
- The 8-byte transposition digest saves 5.8% ± 2.6% CPU (six paired runs), with bit-identical output; the table shrinks from 1.3 MB to 76 kB.

## Verdict
- The prior is the axis. The shipped `prior_temp=4` threw away 7 of 8 points.
- The budget looked dead only because the prior was flat.
- Hard truncation is not needed.
- Gradient ordering was kept (it is cheap) but is not where the strength is.

## Next
- `41e9d70` shipped the quality prior as the default (`mcts:2048` ≡ `quality`).
- The "+3.04 for 8x" claim did not replicate later: +0.03 paired, in [2026-09-08-tzolkin-mcts-v6-shallow-sweep](../2026-09-08-tzolkin-mcts-v6-shallow-sweep/README.md). The budget only came alive once `c_puct` was fixed ([2026-09-08-tzolkin-mcts-cpuct-budget-ridge](../2026-09-08-tzolkin-mcts-cpuct-budget-ridge/README.md)).
- `priors=grad` as the prior was later settled negative (-0.77 at cp=2, -4.04 at cp=0.02).

## Sources
- `git show f0e8101 b274bbe 41e9d70`.
- `rs/docs/OVERNIGHT.md` § "Known, measured, not yet landed" and § "The reigning champion".
- Confidence: numbers as reported. The block counts for several rows are not given, and the run files are lost.
- Subagent transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a6061644412431003.jsonl` (18:42-19:21 UTC), `agent-acd4a7d1c73e153c8.jsonl` (22:33-22:55), `agent-a1be8a521720a41f4.jsonl` (22:58-00:34).
