---
id: 2026-12-22-mtg-value-race-features
title: Does the value estimate lack race and clock information that hand-computed features can supply?
area: mtg
kind: probe
status: done
started: 2026-12-22 15:35
ended: 2026-12-22 15:55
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
`results/value_fit.txt`, `results/value_fit.json`. 20,000 games; test = 6,000 games, 656,377 decisions (the script's "test 662,377"
counts chunk 13's neighbours too: bands cover turns 1-99). Explained variance of the win / share on the correct side:

| game turns | count | count + race | observation | observation + race | net's value head | net's critic |
|---|---|---|---|---|---|---|
| 1-4 | 0.020 / 55% | 0.037 / 57% | 0.026 / 56% | 0.039 / 58% | 0.046 / 59% | 0.055 / 59% |
| 5-8 | 0.114 / 63% | 0.144 / 65% | 0.135 / 65% | 0.154 / 66% | 0.149 / 66% | 0.164 / 67% |
| 9-12 | 0.295 / 73% | 0.339 / 75% | 0.328 / 75% | 0.348 / 76% | 0.309 / 74% | 0.348 / 76% |
| 13-16 | 0.454 / 80% | 0.505 / 82% | 0.494 / 82% | 0.512 / 82% | 0.425 / 79% | 0.507 / 83% |
| 17-22 | 0.519 / 83% | 0.573 / 85% | 0.556 / 84% | 0.568 / 85% | 0.456 / 81% | 0.570 / 85% |
| all | 0.329 / 74% | 0.371 / 76% | 0.360 / 75% | 0.375 / 76% | 0.318 / 74% | 0.378 / 76% |

Paired differences over test games (95%):
- observation + race minus observation: all +0.015 [+0.011, +0.019]; turns 5-8 +0.018 [+0.012, +0.024]; 9-12 +0.020
  [+0.015, +0.025]; 13-16 +0.017 [+0.012, +0.023].
- count + race minus count: +0.042 [+0.036, +0.046]. Count + race minus observation: +0.011 [+0.006, +0.015]: 61 numbers do a
  little better than the 576-byte observation in the same fit.
- observation (fitted offline) minus the net's value head: +0.042 overall; +0.069 at turns 13-16, +0.100 at 17-22.
- count + race minus the net's critic: -0.007 [-0.012, -0.002].

## Verdict
By the rule: **no encoder change for these features alone.** They help beyond the observation in every band and the intervals are
clear of 0, but by 0.012 to 0.020, under the 0.02 bar overall and in two of the three bands.

Two things the table shows besides:
- Every good fit ends at the same place, about 0.37 to 0.38 over all turns: the count plus race features, the whole observation with
  them, and the run's own critic. More inputs of this kind don't move it. What is left is mostly what hasn't happened yet (draws, the
  hidden hand, play), not what the estimate fails to read off the board.
- The net's public value head is the weak one, not the critic: from turn 9 it is below the six-number count plus nothing (0.425
  against 0.454 at turns 13-16), and 0.07 to 0.10 below an offline fit on its own inputs. The report's finding ("no better than
  counting") is about this head. It is the estimate a search would ask at its leaves.

Limits: one net (play-steps i00080, no floor), FDN, self-play games at sampling temperature 1; the features are my own quick ones,
not the floor's look-ahead numbers.

## Next
- If search as a player comes back: don't use the value head as it is. Fit a public value estimate offline on many games (the
  `obs` or `race` row here), or train the head with the critic's recipe (its own net, a window of games). A test: search with each
  leaf estimate, same deals.
- The race features are cheap to add when the encoder is next changed for another reason; not worth a change by themselves.
- What limits the critic is luck, so the test that matters is the critic that sees the coming draws
  (`2026-12-22-mtg-credit-estimators`).

## Sources
- `mtg/data.nosync/lab/sp-steps80` (games), `mtg/data.nosync/lab/credit/feat` (features).
- `reports/Search and training vs Magic 2026-12-22.md` section 2.
