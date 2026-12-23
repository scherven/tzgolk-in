---
id: 2026-12-22-mtg-critic-sees-options
title: Does the critic predict results better when it reads the options' rows?
area: mtg
kind: probe
status: done
started: 2026-12-22 17:36
ended: 2026-12-22 17:38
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
`results/fit.txt`, `results/fit.json`. Explained variance of the win on test games (662,377 decisions):

| decisions | dense | + options' rows | difference (95%) |
|---|---|---|---|
| all | 0.365 | 0.376 | +0.010 [+0.008, +0.013] |
| priority | 0.328 | 0.337 | +0.009 [+0.006, +0.012] |
| attack | 0.418 | 0.436 | +0.019 [+0.015, +0.022] |
| block | 0.367 | 0.384 | +0.017 [+0.013, +0.022] |
| target | 0.433 | 0.431 | -0.001 [-0.006, +0.004] |

## Verdict
**Just under the bar**: +0.019 at attacks and +0.017 at blocks against the 0.02 set beforehand, both clearly above 0. The gain
is real but small, about the size of the race features' (+0.015, `2026-12-22-mtg-value-race-features`).

So the two combat records and this one fit together like this: the options' rows predict a good part of where V moves during a
declaration (0.10 and 0.29 of that movement), but that movement is a small part of what decides the game, so the critic's
overall error barely changes. For credit the first matters more than the second: at a block step the advantage is V's
movement, and a third of it is the critic's blindness, not the blocker's choice.

Limits: one net (play-steps i00080), no floor; pooled rows, not a critic that reads each option.

## Next
- The test that would settle it: cross-fitted V with these inputs, then real gain by kind with `ppo_noise.py worth` (does the
  block and attack signal get cleaner?). Not run today.
- Cheap to try in training regardless: one flag giving the critic the pooled rows.

## Sources
- `mtg/data.nosync/lab/sp-steps80`.
