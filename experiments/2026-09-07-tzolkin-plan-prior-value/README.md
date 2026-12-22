---
id: 2026-09-07-tzolkin-plan-prior-value
title: Plan workstream, phase-weighted value head vs plan-biased MCTS prior
area: tzolkin
kind: arena
status: done
started: 2026-09-07 15:13
ended: 2026-09-07 20:33
machine: mac
asked_by: user ("it should have a different heuristic based on the phase of the game ... have it investigate what shape this c[ould take]" 18:11 UTC; "can we fix the Tikal issue with the plan idea?" 18:29 UTC; both c022ad4d 2026-09-07)
recorded: reconstructed (commits a32ded0/cb64eae/ac2e46e + plan subagent transcripts a4cd52b521, a61a8cf58c, a443ddff75, a2d4ead66e)
related: [2026-09-07-tzolkin-mcts-prior-edge-order, 2026-09-08-tzolkin-tui-legibility]
---

## Question
Does a game-long plan help MCTS? There were two channels for it:
- a phase-weighted value head (`PlanEvaluator`, per-day weights over the eight `eval::components` terms);
- a prior bias toward moves that advance a committed `Line` (Skulls / Construction / Temples).

How much is each worth, and do they add?

## Setup
- Recovered, verbatim, under `code/<agent-id>/`:
  - `bias.rs`, `plan_price_block.rs`: scratch drafts.
  - `paired.py`.
  - `grid.sh`, `focus.sh`.
  - `run.sh`, `ksweep.sh`, `p1..p6.sh`, `pg.sh`, `chain*.sh`, `summary.sh`, `compares.sh`: the planlab sweep drivers that produced the +14.89/+8.61/+17.49 arms.
- All planlab and arena commands are in `code/planlab-and-arena-commands.log`.
- Code:
  - `a32ded0`: `rs/src/plan.rs` (`Schedule`, `Line`, `days_to_reach`, `draft_value`, `PlanEvaluator`) and `rs/src/bin/planlab.rs`.
  - `cb64eae`: `PlanBias`, `BiasWeights`, `PricedBias`, `temple_target`.
  - `ac2e46e`: the measurements and fits.
- Arena: `mcts:256` on both sides, identical config and sims, so only the evaluator or the prior differs. Rotation-block centred score.
- Null: `PlanEvaluator::identity()` against `HeuristicEvaluator` gives +0.00, zero-width.
- Controls:
  - blind bias (same edges promoted, no leader test);
  - shuffled bias (same multiset of multipliers, permuted);
  - `Priors::OnePly`.

## Decision rule
None written.

## Results
| arm | centred | 95% CI | blocks |
|---|---|---|---|
| plan value, uniform priors | **+14.89** | +14.15..+15.62 | 300 |
| heuristic value, plan priors | **+8.61** | +7.85..+9.38 | 240 |
| both | +17.49 | +16.59..+18.38 | 240 |

- Strongly sub-additive: 14.89 + 8.61 = 23.5 against 17.49 observed. Paired, adding the prior to the value head is worth only +2.28. At 1,024 sims the value head grows and the prior shrinks.

Prior controls:

| contrast | centred |
|---|---|
| plan prior vs blind bias | +5.35 |
| plan prior vs shuffled bias | +10.03 |
| shuffled bias alone | -1.41 |
| plan prior vs `Priors::OnePly` | +7.15 |

The plan prior costs 5.6 ns/edge against OnePly's 123.8, i.e. 4.5% of the cost.

Value head per-term ablation (owned by the eval workstream; see `tzolkin-eval-` records):

| term | contribution to the +18.97 |
|---|---|
| board | +11.85 |
| engine | +8.71 |
| temple | -3.86 |
| calendar shape | +4.25 (78% is a flat rescale) |

Negative results:

| idea | result | why |
|---|---|---|
| `focus` (convexity) | +0.03 at 0.5, -1.00 at 8, -3.57 at 16 | — |
| naming the temple | -0.74 | it changes the top edge at only 2.1% of nodes |
| `bias_place` | **-17.76** paired | `lines_placed` resolves a whole gear, so at k=32 it forbids Palenque and Uxmal |

## Verdict
- The plan prior's gain comes from classification, not concentration (the shuffled control proves it).
- Most of the value head's gain is the heuristic evaluator being mis-priced (board and engine over-priced 2–4x). It is not a plan.
- The two channels overlap heavily.

## Next
- The finding fed the evaluator re-pricing (`94d85f3`, eval workstream).
- After that re-pricing, `plan.rs`'s fit composes multiplicatively with the new scales and needs a refit before its numbers mean anything (OVERNIGHT.md § Coupling).
- The plan prior was never adopted into the champion: the champion uses `eval::heuristic` for prior and leaf, so the TUI deliberately does not surface `plan.rs` (`8f18f75`, FINDINGS-tui T8).
- Do not retry `focus`, `bias_place` or temple naming without a new mechanism.

## Sources
- `git show a32ded0 cb64eae ac2e46e`; `rs/src/bin/planlab.rs`.
- `rs/docs/OVERNIGHT.md` § "Known, measured" (board=0.5 corroboration, -3.86 temple) and § Coupling.
- Confidence: numbers as reported in the commits. The planlab output files are lost.
- Subagent transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a4cd52b5214c81a15.jsonl`, `agent-a61a8cf58ce1374a3.jsonl`, `agent-a443ddff75102dbb9.jsonl`, `agent-a2d4ead66e3f44dc1.jsonl` (2026-09-07 18:13-00:59 UTC).
