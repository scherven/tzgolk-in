---
id: 2026-12-22-mtg-credit-lambda-ab
title: Shorter credit in training: GAE lambda 0.5 against 0.85 from random weights, two seeds
area: mtg
kind: test
status: done
started: 2026-12-22 15:52
ended: 2026-12-22 20:30
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-model-small-tests]
---

## Question
`2026-12-22-mtg-credit-estimators` measured, on the play-steps net, that an update with GAE lambda 0.5 carries about 1.33 times the
real gain of one with 0.85 at equal noise (0 gives 1.41), although more of such a step follows the critic's errors (real share 0.43
against 0.70). That is a first-order measure at one trained net. Does lambda 0.5 give a stronger net in actual training from random
weights, where the critic starts out knowing nothing? Asked by the user's "keep testing stuff until i return" (2026-12-22); the
answer sets lambda for the model's long run (the plan has 0.85).

## Setup
- Recipe: arm B of `mtg/MODEL_TRAINING_PLAN.md` (no floor, `--mode 1`, because it is 4.7 times as fast and the question is about the
  update, not the floor), from random weights: 100 updates of 1,000 games, 3 passes, lr 3e-4 falling to 3e-5 over the last 40,
  clip 0.2, entropy 0.01, detached dense critic (window 20), 20% of games with one past seat, weights averaged over the last 25.
- Arms: `--gae 0.85` (base) and `--gae 0.5`, seeds 1 and 2. Runs `cl-g85-s1`, `cl-g50-s1`, `cl-g85-s2`, `cl-g50-s2`.
- Job: trainctl `credit-lab` on the PC (`lab_queue.py` lane, 14 threads), steps `1xx` and `2xx`; each run is a `run_step.py` step.
  Program: this computer's newest `mtg-play` (pinned by the queue). Decks: human FDN decks. About 40 minutes a run.
- Matches (`mtg-play arena`, each deal from both seats, averaged nets of the last update): g50 against g85 of the same seed, 2,000
  deals; then each net against phase's AI (`bot:phase`), 300 deals.
- Other load: the PC was idle when this started (the four-arm job `model-tests-3` was stopped by its session).

**Added 18:06, after seed 1's match** (0.496 +- 0.012) **and `2026-12-22-mtg-credit-lambda-by-stage`** (the offline gain is 1.18
at update 20 and 1.31 at update 100): one more arm outside the rule, `cl-cg50-s1`, which continues base's seed-1 run for 50
updates at lambda 0.5 (lr 1e-4 to 3e-5), against `cl-cg85-s1`, the same continuation at 0.85. Match `cg50-vs-cg85-s1`.

## Decision rule
Set before the start; the rule of the four-arm test. Lambda 0.5 replaces 0.85 in the recipe if it beats it by more than 2 standard
errors pooled over the two seeds and is ahead in both. If 0.85 wins by the same rule, the gradient measure misleads for this choice
and lower lambdas are dropped. In between: no clear difference, keep 0.85. The matches against phase's AI are for information.

## Results
`results/report-1910.txt` (from `code/report.py`). 100 updates of 1,000 games from random weights; matches of 2,000 deals
between the averaged nets at update 100.

| | seed 1 | seed 2 | pooled |
|---|---|---|---|
| lambda 0.5 against 0.85 | 0.496 +- 0.012 | 0.472 +- 0.012 | **0.484 +- 0.008** |
| against the heuristic bot, 0.85 / 0.5 (200 deals) | 0.765 / 0.828 | 0.794 / 0.789 | |
| entropy at the end (action / sub-action), 0.85 | 0.36 / 0.28 | 0.38 / 0.28 | |
| entropy at the end, 0.5 | 0.30 / 0.27 | 0.28 / 0.24 | |

No warning signs in either arm: parity under 1e-4, critic EV 0.37 to 0.39, decisions a game alike.

**Follow-up arm** (`results/report-2028.txt`): continuing base's seed-1 run for 50 updates, lambda 0.5 against 0.85:
0.485 +- 0.011 (2,000 deals). Entropy at the end 0.28 / 0.20 against 0.34 / 0.24.

## Verdict
**Lambda 0.5 is worse than 0.85**, by the rule turned around: pooled 0.484 +- 0.008 and behind in both seeds. Continuing from
a trained net, where the offline measure said the gain should be largest, it is behind by the same amount (0.485 +- 0.011).
Keep 0.85.

This contradicts `2026-12-22-mtg-credit-estimators` (1.33 times the real gain offline). The offline number is the gain of one
small step from one net, per unit of noise. Over a run, the arm that leans more on the critic also ends more certain
(entropy 0.28 against 0.37) and weaker. The measure's "real share" column (0.44 at 0.5 against 0.71 at 0.85: how much of the
step follows results and not the critic's errors) pointed the right way; the gain ratio did not.

## Next
- Don't pick credit arms by the offline gain ratio alone; an arm that lowers the real share needs a training check first.
- Untested: whether the loss is the faster drop in entropy (try 0.5 with a larger entropy bonus) or the critic's bias itself.
- The phase-bot matches (`*-vs-phase-*`, 300 deals each) were still running when this was written; `code/report.py` prints them.

## Sources
