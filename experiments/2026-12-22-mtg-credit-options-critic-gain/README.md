---
id: 2026-12-22-mtg-credit-options-critic-gain
title: Does a critic that reads the options' rows give cleaner updates, at combat steps and overall?
area: mtg
kind: probe
status: running
started: 2026-12-22 17:42
ended: 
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

## Verdict

## Next

## Sources
