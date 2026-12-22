---
id: 2026-12-22-mtg-credit-action-critic
title: A critic that judges each action (Q minus V) as the advantage: real signal against plain GAE
area: mtg
kind: probe
status: running
started: 2026-12-22 16:20
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-credit-by-kind-keep]
---

## Question
`mtg/MODEL_TRAINING_PLAN.md` holds back one idea: a critic that judges each action instead of each position (VRPO,
arXiv 2605.19235), "try it if the main run stalls". `2026-12-22-mtg-credit-by-kind-keep` found that attacks and blocks carry about
half of an update's real gain while the position critic credits them with a fraction of it. Before anyone builds it into the
trainer: on logged games, does an advantage made from an action-value critic (Q of the action taken minus V, blended with what
came after) carry more real signal per game than plain GAE from the same fit? Asked under the user's "keep testing stuff until i
return" (2026-12-22).

## Setup
- Data, net and measure as in `2026-12-22-mtg-credit-estimators` (20,000 games of play-steps i00080, real gain judged by the lambda 1
  gradient with the run's own critic).
- `code/q_fit.py`: V and Q fitted together, 5 folds (chunk number mod 5), 4 passes; Q's residual per legal action from the action's
  feature row (which in steps mode holds the fight's facts) and its id, centred under the collecting policy; V = sum over legal
  actions of pi x Q. Output to `mtg/data.nosync/lab/credit/crit-q`.
- `mtg/tools/ppo_noise.py` (this commit): `qgaeL` = (Q - V) + L x [(next V or the result) - Q + the next decision's advantage].
  L 0 is Q - V alone, L 1 is result - V. Command: `ppo_noise.py grads --critic .../crit-q --out .../g-q --variants
  gae0.85,gae0.8,gae0.5,gae0.0,gae1.0,qgae0.0,qgae0.3,qgae0.5,qgae0.7,qgae0.85,qgae0.95,ent`, then `worth --judge-out .../base`.
- Foreground on the GPU, 2 CPU threads, while the lambda A/B trains.

## Decision rule
Set before the fit. The action critic is worth building into the trainer if its best `qgae` row has at least 1.22 times the real
gain of the best plain `gae` row made from the same fit's V, with the 95% interval of that ratio clear of 1. Otherwise it stays
held back. (Against the base, lambda 0.85 with the run's critic, is reported too but decides nothing: a new V fit alone may differ.)

## Results

## Verdict

## Next

## Sources
