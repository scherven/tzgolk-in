---
id: 2026-12-22-mtg-credit-by-kind-keep
title: Where the update's real signal sits: by kind of decision, by stage, and with only the top share of decisions kept
area: mtg
kind: probe
status: running
started: 2026-12-22 16:05
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-model-small-tests]
---

## Question
Follow-up to `2026-12-22-mtg-credit-estimators`, same games and measure (the user, 2026-12-22: "keep testing stuff until i return").
1. Which decisions carry the real signal of an update: priority, attacks, blocks, targets, mulligans; early, middle or late turns?
   This says where reshaping moves (attack sets, whole-turn lines) could pay.
2. Does keeping only the top share of decisions by |advantage| (`ppo.py --adv-keep`, arm C of the model tests, taken from manabot)
   raise the real gain per step of equal noise, before that arm spends a night of training?

## Setup
- Data, net, critic and measure as in `2026-12-22-mtg-credit-estimators` (20,000 games of play-steps i00080; real gain judged by the
  lambda 1 gradient over all decisions).
- Code: `mtg/tools/ppo_noise.py` with the new `@keepF` part (this commit). Command: `ppo_noise.py grads --out
  mtg/data.nosync/lab/credit/parts --variants ...` then `stats` and `worth`, run in the foreground on the GPU while the lambda A/B
  trains (2 CPU threads).
- Variants: `gae0.85` and `gae0.5`, each whole and `@keep0.25`, `@keep0.5`; `gae0.85@` priority, attack, block, target, mulligan,
  turns1-6, turns7-12, turns13-99.
- Note: a part's Adam scaling is that of the whole variant, so a part's "equal noise" is approximate.

## Decision rule
Set before the run. The filter is supported if `@keep0.25` has at least 1.22 times the real gain of its whole variant with the
interval clear of 1; contradicted if it is below 1 with the interval clear of 1. The parts by kind and stage are descriptive: no rule.

## Results

## Verdict

## Next

## Sources
