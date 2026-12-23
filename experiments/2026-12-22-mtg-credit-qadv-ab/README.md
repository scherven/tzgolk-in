---
id: 2026-12-22-mtg-credit-qadv-ab
title: The action critic in training: ppo.py --qadv 0.3 against the same recipe without it, from random weights
area: mtg
kind: test
status: done
started: 2026-12-22 16:09
ended: 2026-12-22 20:30
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-action-critic, 2026-12-22-mtg-credit-lambda-ab]
---

## Question
`2026-12-22-mtg-credit-action-critic` measured offline that an advantage from an action-value critic carries 2.4 to 2.6 times the
real gain of the plan's lambda 0.85 per step of equal noise. Does it make a stronger net in training from random weights, where
the action critic has to be learned alongside from each update's games? (The user, 2026-12-22: "keep testing stuff until i
return".) If yes, it belongs in the model's recipe before the long run.

## Setup
- Code: `selfplay/train/qadv.py` and `ppo.py --qadv L` (this commit). The action critic is a separate small net (dense
  observation, the 4 hidden-hand numbers, each legal action's feature row and id), fitted by squared error to the one-step change
  of the critic, on the last 10 updates' games; it judges an update's games before training on them; plain GAE for the first two
  updates. The critic's own target is unchanged. Off by default: other runs are not affected.
- Smoke test (5 updates of 100 games, `--qadv 0.3`): runs, parity 1.4e-6, the action critic's residual correlates 0.08 to 0.15
  with the value changes of games it has not seen.
- Arm: `--qadv 0.3` (the offline gain at 0.3 was 2.36 against 2.56 at 0, and some of the result still gets through), otherwise
  the recipe and seeds of `2026-12-22-mtg-credit-lambda-ab`: no floor, 100 updates of 1,000 games, `--gae 0.85` for the critic's
  target. Runs `cl-q30-s1`, `cl-q30-s2`. Base: that record's `cl-g85-s1`, `cl-g85-s2`.
- Job `credit-lab` on the PC, steps `102`, `111`, `202`, `211`, and `3012`, `3022` against phase's AI.
- Matches: q30 against g85 of the same seed, 2,000 deals, each from both seats, averaged nets; each against `bot:phase`, 300 deals.

**Added 17:35, after seed 1's match** (q30 lost to base, 0.444 +- 0.012; inside the run the action critic's correlation with the
one-step change fell from 0.06 to 0.01, entropy fell to 0.23 against base's 0.36, KL per update 0.03 to 0.04 against 0.02):
- `code/qadv_stream.py`: the same class fed a fixed policy's games chunk by chunk, to tell "the class can't learn online" from
  "the run undoes it".
- Three more queue steps, seed 1 only, not part of the decision rule above: `cl-cg85-s1` and `cl-cq30-s1` continue base's
  seed-1 run (`--init`, 50 updates, lr 1e-4 to 3e-5), without and with `--qadv 0.3`, the setting nearest the offline measure
  (a trained net); `cl-q70-s1` from random weights with `--qadv 0.7`, where the action critic only removes noise and most of the
  step is still plain GAE. Matches `cq30-vs-cg85-s1`, `q70-vs-g85-s1`, 2,000 deals.

## Decision rule
Set before the start; the four-arm test's rule. `--qadv 0.3` goes into the recipe if it beats the base by more than 2 standard
errors pooled over the two seeds and is ahead in both. If the base wins by that rule, the offline measure doesn't carry over to
training and the idea goes back on the shelf. In between: no clear difference; one more test at `--qadv 0` or with more updates
before deciding. Warning signs that void an arm: parity above 1e-3, always or never passing, entropy collapsing in one kind.

## Results
`../2026-12-22-mtg-credit-lambda-ab/results/report-1910.txt`. Same recipe and base runs as the lambda test.

| | seed 1 | seed 2 | pooled |
|---|---|---|---|
| `--qadv 0.3` against base | 0.444 +- 0.012 | 0.432 +- 0.012 | **0.438 +- 0.009** |
| against the heuristic bot, base / qadv (200 deals) | 0.765 / 0.778 | 0.794 / 0.766 | |
| entropy at the end, base | 0.36 / 0.28 | 0.38 / 0.28 | |
| entropy at the end, qadv | 0.23 / 0.20 | 0.22 / 0.21 | |
| action critic's correlation with the one-step change, last 20 updates | 0.009 | 0.015 | |

Inside the runs the correlation started near 0.06 and fell to 0.01 by update 40; KL per update was 0.03 to 0.04 against base's
0.02. The same class fed a fixed policy's games (`code/qadv_stream.py`, `results/stream-p2.txt`) reaches 0.134, the offline
figure, within ten updates: the class learns; inside training what it knows is gone.

**Follow-up arms** (`../2026-12-22-mtg-credit-lambda-ab/results/report-2028.txt`), seed 1 only, outside the rule:

| | match (2,000 deals) | entropy at the end | action critic's correlation, last 20 updates |
|---|---|---|---|
| `--qadv 0.3` continuing a trained net, against the same continuation without | 0.455 +- 0.012 | 0.22 / 0.18 against 0.34 / 0.24 | 0.027 |
| `--qadv 0.7` from random weights, against base | 0.513 +- 0.012 | 0.28 / 0.24 against 0.36 / 0.28 | 0.050 |

In the continuation the correlation peaked at 0.056 after 7 updates and fell as entropy dropped from 0.37 to 0.25 in 13 updates.
`--qadv 0.7` scored 0.835 against the heuristic bot (200 deals) where base scored 0.765.

## Verdict
**`--qadv 0.3` is worse than base**: pooled 0.438 +- 0.009, behind in both seeds, and behind again when continuing a trained
net (0.455 +- 0.012). The flag stays off by default.

Why, as far as these runs show: the action critic knows a little (correlation 0.13 on a fixed policy). The policy takes that
in within about ten updates, becomes more certain, and from then on the critic's opinion is mostly noise that the policy keeps
following, because at 0.3 two thirds of the step is that opinion. The offline measure (2.4 times the real gain) saw only the
first of those updates.

`--qadv 0.7`, where the action critic mostly removes noise from a step that still follows results, was ahead of base in its
one seed (0.513 +- 0.012). One seed, picked after seeing 0.3 fail: a lead, not a result.

## Next
- A second seed of `--qadv 0.7`, and 0.85, before anything else is built on it.
- If kept: hold the action critic's share of the step down as its correlation falls (it is logged as `q_corr`).

## Sources
