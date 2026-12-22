---
id: 2026-12-22-mtg-credit-qadv-ab
title: The action critic in training: ppo.py --qadv 0.3 against the same recipe without it, from random weights
area: mtg
kind: test
status: running
started: 2026-12-22 16:45
ended: 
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

## Decision rule
Set before the start; the four-arm test's rule. `--qadv 0.3` goes into the recipe if it beats the base by more than 2 standard
errors pooled over the two seeds and is ahead in both. If the base wins by that rule, the offline measure doesn't carry over to
training and the idea goes back on the shelf. In between: no clear difference; one more test at `--qadv 0` or with more updates
before deciding. Warning signs that void an arm: parity above 1e-3, always or never passing, entropy collapsing in one kind.

## Results

## Verdict

## Next

## Sources
