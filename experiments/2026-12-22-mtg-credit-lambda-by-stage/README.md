---
id: 2026-12-22-mtg-credit-lambda-by-stage
title: Is a shorter credit window still better early in training, where the A/B started?
area: mtg
kind: probe
status: running
started: 2026-12-22 17:50
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-credit-lambda-ab]
---

## Question
Offline, at a trained net (play-steps i00080), lambda 0.5 had 1.33 times the real gain of 0.85. In training from random weights,
seed 1 of `2026-12-22-mtg-credit-lambda-ab` showed no difference (0.496 +- 0.012). Is the offline advantage absent at the nets a
fresh run spends its time at (so the two agree), or present there too (so the first-order measure fails to predict training)?

## Setup
- Nets: `cl-g85-s1` (the A/B's base arm, seed 1) at update 20 and at update 100 (`nets/i00020`, `nets/i00100`, raw weights).
- Games: 10,000 self-play games each (`gen_selfplay.py`, mode 1, seeds 41 and 42, the A/B's binary and decks), queue steps
  `2005-gen-e20`, `2006-gen-e100`, `2007`/`2008` gradients in job `credit-lab`. 200 groups of 50 games.
- `ppo_noise.py grads --variants gae0.85,gae0.8,gae0.5,gae0.0,gae0.95,gae1.0,ent,null` with each run's own critic, then `worth`.

## Decision rule
Set before the games exist. At update 20: if lambda 0.5 has under 1.1 times the real gain of 0.85 (or the interval includes 1),
the offline measure and the A/B agree and the advice is "shorter window only late in training". If it is 1.22 or more with the
interval clear of 1 at both nets, the measure does not predict a from-scratch A/B at this length and should not be used to
choose arms without a training check.

## Results

## Verdict

## Next

## Sources
