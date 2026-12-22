---
id: 2026-12-21-lab-net-study-step
title: "One policy update from logged games: PPO's loss or a fit of move values, how many games, how many passes?"
area: mtg
kind: test
status: stopped
started: 2026-12-21 20:59
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-lab-net-study, 2026-12-21-mtg-lab-net-study-combat, 2026-12-21-mtg-lab-ppo-noise]
---

## Question
How should the next run collect and fit per update? A fit on 18,000 logged games of c08 seemed to find +2 points of win rate for a small
step, while a real PPO update on 1,000 games gains nothing on other games (2026-12-21-mtg-lab-ppo-noise). Three things differ between
them: the number of games, the loss (move values fitted against PPO's policy loss), and when training stops. This test changes one at a
time. It serves the user's question "how can we keep feeding feedback between each part of the process so that it can learn as much as
possible?" (2026-12-21); the coordinating session asked for the comparison at 20:48.

## Setup
- Code: `mtg/tools/net_study_step.py` (arms), `mtg/tools/net_study_adv.py` (targets, scoring, `report`), `mtg/tools/net_study.py` (data),
  committed in `9cbb2da` and changed since (final commit: see the end of this record).
- Start of every arm: c08 (`runs/bridge-play/nets/i01960.safetensors`), all weights free, Adam 3e-4, batches of 4,096 decisions.
  - `pg`: the run's own loss (`selfplay/train/ppo.py`): clip 0.2, advantages normalised over the set, entropy bonus 0.01.
  - `fit`: fresh move heads that start at zero learn A ~ base(state) + q(state, move) - c08's average of q.
- Same advantages for both: TD(0.9) returns over two value nets that never saw the game (`a-half0`, `a-half1`, 9,000 games each).
- Games: `lab/sp-c08` (c08 against itself, moves drawn at random by its chances), 1,000 / 4,000 / 18,000 games, other games per seed;
  1 to 10 passes. Test: 4,000 other games (322,475 decisions).
- Score: the arm's direction (one number per legal move), scaled so that the mean KL from c08 is 0.02 for every arm; value of that step
  for the player that draws its moves and for the player that takes its top move (the headline, because that is how nets are deployed);
  95% intervals by resampling games and seeds. First order: one changed decision at a time.
- Control: "sharper", c08 merely made less random at the same KL.
- Commands (GPU lane): `net_study_step.py run --minutes 13`, repeated until done; `net_study_adv.py sharper 's-fit-...' 's-pg-...'`.
- No arm for phase's AI: nothing is played here, only logged games of c08 are fitted.

## Decision rule
Written at 20:55, before the first arm ran (rule 8 of `mtg/research/bridge2/04-net-study.md`): the factor whose change moves the gain by
more than its paired interval is the one to change in the next run. If c08 merely made less random gains as much at the same KL, the
update taught nothing.

## Results
Running. Steps: `044-netstudy-step1` (old code, 4.0 GB of memory and 0.5 s per batch, stopped after 3 of 6 passes of the first arm),
`044-netstudy-step2` (the same arm goes on; big arrays memory-mapped, batches padded to round shapes).

## Verdict
Open.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (the rest of the one-step comparison) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Open.

## Sources
Live record. Queue logs `mtg/data.nosync/lab/queue/gpu/044-netstudy-step*.log`; directions per arm in `mtg/data.nosync/lab/net-study/preds/s-*.npz`.
