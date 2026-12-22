---
id: 2026-12-22-mtg-critic-sees-options
title: Does the critic predict results better when it reads the options' rows?
area: mtg
kind: probe
status: running
started: 2026-12-22 17:45
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-critic-combat-sight, 2026-12-22-mtg-value-race-features]
---

## Question
The critic's change across a combat declaration is partly knowable before the choice from the options' rows (0.10 of it for
attacks, 0.29 for blocks; `2026-12-22-mtg-credit-critic-combat-sight`). Those figures are about V's own movement. Does a critic
that reads the options' rows predict who wins better, at combat steps and overall? If so the fix is one input to the critic.

## Setup
- Data: the 20,000 games of `2026-12-22-mtg-credit-estimators` (play-steps i00080, steps mode, no floor).
- Code: `code/critic_options.py DATA results/fit.json`. Two fits of who wins, same net and schedule: `dense` (observation +
  hidden-hand numbers, the run's critic's inputs) and `options` (dense + the legal options' rows pooled by mean and max, + how
  many). Train chunks 0-12, early stop 13, test 14-19, 3 seeds averaged, paired bootstrap over games.

## Decision rule
Set before the fit, same bar as the race features: worth a critic input if explained variance rises by at least 0.02 at attack
steps or at block steps, interval clear of 0. Under 0.01 at both: the value movement the options predict is short-lived (it
washes out by the end of the game) and not worth an input.

## Results

## Verdict

## Next

## Sources
