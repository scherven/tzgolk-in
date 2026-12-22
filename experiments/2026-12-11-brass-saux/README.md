---
id: 2026-12-11-brass-saux
title: 4p-saux and 4p-saux-hi, search as an auxiliary target on top of PPO
area: brass
kind: run
status: done
started: 2026-12-11 09:37
ended: 2026-12-11 19:38
machine: mac
asked_by: user
recorded: reconstructed (run folders, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-search80-distill, 2026-12-11-brass-distill-target-check]
---

## Question
Keep PPO on every decision and add the search's confident best move as a small extra loss: does that absorb some of the search's +4 VP without the collapse? The user: "Yes, try it."

## Setup
- Code: `dc3beb8` (`play=net`, `frac`, `--search-coef`, `--search-conf` in `selfplay/src/runner.rs`, `search.rs`, `ppo.py`), campaign `brass/ai/campaigns/saux4p.json`.
- Games sampled from the net; 5% of turn decisions also searched (16 sims, k 4, 10 turns); extra cross-entropy to the search's best move on rows where the improved policy puts ≥ 0.9 on one move (~68%). Window 1. From i2603 with 4p-cont's settings, so 4p-cont's eval curve is the control.
- 4p-saux coef 0.5; 4p-saux-hi coef 2.0. ~75–120 s/iteration; 302 and 298 iterations in 10 h.

## Decision rule
Stated at launch: beat 4p-cont's curve (+0.4 to +0.9 VP at 400 iterations) vs i2603.

## Results
| Iteration | 4p-saux (0.5) | 4p-saux-hi (2.0) | 4p-cont (control) |
|---|---|---|---|
| 25 | −6.6 | −11.9 | −0.3 |
| 100 | −9.8 | −18.2 | +0.9 |
| 200 | −12.0 | −17.9 | +0.1 |
| 275 | −10.9 | −18.0 | +1.2 |

Entropy flat (0.43–0.47). Search loss started 0.30–0.36. `results/eval_summary.txt`.

## Verdict
Failed, and the damage grows with the weight while entropy stays steady. Likely cause (not tested directly): the search loss was averaged over its own rows (~2% of each minibatch), so each searched row weighed 25–100× a PPO row at lr 3e-4, pushing mostly noise.

## Next
Led to the offline checks of whether the target is good and learnable ([2026-12-11-brass-distill-target-check]).

## Sources
`brass/data.nosync/runs/4p-saux`, `4p-saux-hi`, `brass-saux.log`; `selfplay/LEAGUE.md`; transcript d34fba56 14:42Z Dec 11, 00:10Z Dec 12. High confidence.
