---
id: 2026-12-22-mtg-credit-options-critic-gain
title: Does a critic that reads the options' rows give cleaner updates, at combat steps and overall?
area: mtg
kind: probe
status: done
started: 2026-12-22 17:42
ended: 2026-12-22 17:46
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-critic-sees-options, 2026-12-22-mtg-credit-by-kind-keep, 2026-12-22-mtg-credit-estimators]
---

## Question
A critic that reads the options' rows predicts results only 0.02 better at combat steps (`2026-12-22-mtg-critic-sees-options`),
yet the dense critic's movement across a block is a third predictable from those rows. Advantages are made of that movement.
So: do updates computed with the option-reading critic carry more real gain, at attack and block decisions and overall?

## Setup
- Data and net: the 20,000 games and play-steps i00080 of `2026-12-22-mtg-credit-estimators`.
- `code/crit_cross.py DATA mtg/data.nosync/lab/credit`: 5-fold cross-fitted V, same MLP, inputs `dense2` (control) and `opt`.
- `mtg/tools/ppo_noise.py grads --critic crit-dense2|crit-opt --out g-dense2|g-opt --variants
  gae0.85,gae0.8,gae0.5,gae0.0,gae1.0,gae0.85@priority,gae0.85@attack,gae0.85@block,ent`, then
  `worth --judge-out base --versus g-dense2:VARIANT` on `g-opt`, row against the same row.

## Decision rule
Set before the fit. The options input is worth a trainer flag and an A/B if, against the control critic's same row, the
whole update at lambda 0.85 or at 0.5 has at least 1.22 times the real gain with the 95% interval clear of 1; or the attack and
block parts both do. Descriptive otherwise.

## Results
`results/crit_cross.txt`, `results/worth-dense2-vs-base.txt`, `results/worth-opt-vs-dense2.txt`. 400 groups of 50 games.
Cross-fitted explained variance: control 0.364, with options 0.375.

Real gain of the option-reading critic's update against the control critic's same row:

| update | real gain (95%) | real share of the signal: control, options |
|---|---|---|
| whole, lambda 0.85 | 1.00 +- 0.08 | 0.70, 0.83 |
| whole, lambda 0.5 | 0.99 +- 0.10 | 0.44, 0.59 |
| whole, lambda 0 | 0.95 +- 0.10 | 0.32, 0.44 |
| priority decisions | 1.08 +- 0.17 | 1.04, 1.16 |
| attack decisions | 0.97 +- 0.09 | 1.49, 1.60 |
| block decisions | 1.03 +- 0.24 | 3.22, 3.22 |

The control critic against the run's own, lambda 0.85: 1.08 +- 0.05.

## Verdict
**No gain.** Every row is 1 within its interval; the rule (1.22, clear of 1) fails for the whole update and for combat.
What the options' rows explain of the critic's movement in combat is common to whatever is chosen there, so it cancels out
of the policy gradient: a baseline error that doesn't depend on the action adds noise but little of it here.
One side effect, not a gain: less of the step follows the critic's own errors (real share 0.83 against 0.70 at lambda 0.85).

With `2026-12-22-mtg-credit-estimators` (tokens, future draws) this is the third better-informed critic that leaves the real gain
of an update where it was. A better position critic is not where the signal is.

## Next
- Stop on critic inputs. What moved real gain today: lower lambda, and an action critic (offline only so far).

## Sources
- `mtg/data.nosync/lab/credit/{crit-dense2,crit-opt,g-dense2,g-opt,base}`.
