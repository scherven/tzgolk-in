---
id: 2026-12-22-mtg-value-race-features
title: Does the value estimate lack race and clock information that hand-computed features can supply?
area: mtg
kind: probe
status: running
started: 2026-12-22 15:35
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators]
---

## Question
Second of the three issues in `reports/Search and training vs Magic 2026-12-22.md` (the user, 2026-12-22: "what are ways that we can
fix those actual issues from the report", "keep testing stuff until i return"): after turn 8 the net's win estimate is no better than
a six-number material count. Is that because the inputs lack what a player reads off the board (who is racing whom, flying damage
against blockers, what the hand can still do), or because the outcome is simply that noisy? If hand-computed race features lift a
held-out fit clearly, they are worth adding to the encoder (and the floor already computes some of them); if not, inputs are not the
lever for the value estimate.

## Setup
- Earlier work: the report's table (value head vs count, r011, 39,000 decisions); `2026-12-21-mtg-lab-net-study` (15x the weights
  gained ~0.005 EV, extra targets nothing on 5,000 games). Neither tried new inputs.
- Data: the 20,000 self-play games of play-steps i00080 from `2026-12-22-mtg-credit-estimators` (`mtg/data.nosync/lab/sp-steps80`,
  with `mtg-play extras` tokens). Train chunks 0-12, early stopping on 13, test 14-19.
- Code in `code/`: `race_features.py` (40 features from the tokens: attack power, fliers, blockers, damage that gets through if every
  blocker stops the biggest attacker, clocks, lethal next attack, castable and stuck cards in hand, open mana), `value_fit.py`
  (MLP 2x256, log-loss, 3 seeds averaged; the net's own value head and critic recalibrated on the training chunks).
- Command: `python code/race_features.py DATA mtg/data.nosync/lab/credit/feat`, then
  `NOISE_RUN=.../runs/play-steps NOISE_NET=.../nets/i00080.safetensors python code/value_fit.py DATA FEAT results/value_fit.json`.
- Arms: count, count + race, the net's dense observation, observation + race, the net's value head, the net's critic.
- No phase-AI arm: an offline fit, no games played.

## Decision rule
Set before any fit. Race features are worth an encoder change if, on test games, over all turns and in at least two of the bands
5-8, 9-12, 13-16: (a) observation + race beats observation alone by 0.02 explained variance or more, and (b) the paired bootstrap
interval over games is clear of 0. If only count + race beats count, the features repeat what the observation already holds. If
neither, the value estimate's limit is not its inputs.

## Results

## Verdict

## Next

## Sources
