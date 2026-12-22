---
id: 2026-12-22-mtg-credit-lambda-by-stage
title: Is a shorter credit window still better early in training, where the A/B started?
area: mtg
kind: probe
status: done
started: 2026-12-22 17:50
ended: 2026-12-22 18:08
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
`results/worth-e20.txt`, `worth-e100.txt`, `stats-e20.txt`, `stats-e100.txt`. 10,000 games and 200 groups per net. Null control
z -0.5. The third column is from `2026-12-22-mtg-credit-estimators` (another run, 400 groups).

| | cl-g85-s1, update 20 | cl-g85-s1, update 100 | play-steps, update 80 |
|---|---|---|---|
| real gain, lambda 0.5 against 0.85 | 1.18 +- 0.11 | 1.31 +- 0.23 | 1.33 +- 0.13 |
| real gain, lambda 0 against 0.85 | 1.20 +- 0.17 | 1.55 +- 0.33 | 1.41 +- 0.21 |
| critical batch at 0.85 (games, Adam units) | 2,350 | 8,700 | 13,500 |
| critical batch at 0.5 | 1,080 | 3,670 | 4,600 |
| share of a 1,000-game update that is signal, 0.85 | 30% | 10% | 7% |

## Verdict
**In between, by the rule: neither branch.** At update 20 the shorter window is ahead by 1.18 (interval 1.07 to 1.29): above
the 1.1 that would have meant "absent early", below the 1.22 that would have meant "present throughout".

What it shows: the noise problem grows with training. Early, a 1,000-game update is 30% signal and the choice of lambda matters
little; by update 100 it is 10% and the shorter window is worth 1.3 times. A 100-update A/B from random weights spends most of
its updates where the two arms differ by under 20% per step, and that agrees with its seed-1 result (no difference).
So the offline measure and the A/B don't contradict each other, but the A/B as designed could not have seen the effect:
the place to test credit fixes is late in a long run, continuing from a trained net.

## Next
- Test credit changes by continuing a trained run (as the `cl-cg85-s1` / `cl-cq30-s1` pair does), not from random weights.
- A lambda that falls as training goes (0.85 early, 0.5 late) costs nothing and matches these numbers.

## Sources
- `mtg/data.nosync/lab/sp-e20`, `sp-e100`, `mtg/data.nosync/lab/credit/g-e20`, `g-e100`.
