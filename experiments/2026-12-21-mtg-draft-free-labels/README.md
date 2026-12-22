---
id: 2026-12-21-mtg-draft-free-labels
title: Two drafters from the same start: reward from free play-training games against reward from label games
area: mtg
kind: run
status: stopped
started: 2026-12-21 22:50
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-lab-scorer-arms, 2026-12-21-mtg-lab-forensics-games, 2026-12-18-mtg-bridge-run]
---

## Question
"How can we keep feeding feedback between each part of the process so that it can learn as much as possible?" (user, 2026-12-21 18:06). In the
bridge run the drafter gained 16 points in its first cycle and nothing in the next eight. Report 02 blames luck in its reward: every refit of the
deck scorer rested on about 150,000 label games, and the drafter learned the scorer's mistakes. The play run's own training games give a scorer from
786,000 games for nothing. Does a drafter trained on that one get better again? And can a second scorer, fitted on games the first never saw, tell
in advance what the real games will say?

## Setup
- Both drafters start from the last accepted one, `runs/bridge-draft/nets/i03080`, and train 150 iterations of 1,000 pods with the bridge run's
  settings (lr 3e-4, 3 epochs, minibatch 4,096, 10 warm-up iterations for the new critic, seed 3) and its binary (`runs/bridge-draft/bin/mtg-draft`).
  - **F** (`runs/draft-F`): reward from `lab/bridge2-scorer/s-free-half0.json`, one half of the play run's own games (no label game in it).
  - **L** (`runs/draft-L`): reward from `bridge/s-current.json`, the bridge run's last refit on label games.
  - `--avg 50` also exports averaged nets. They play no part in training or in the rule below.
- Decks (`code/draft_ab.py decks`): each drafter takes every seat of the same 100 pods once, i03080 in the other seven. 800 decks per arm on the
  same packs and seats. Arms: `base` = i03080 with the last refit as builder, `L` with the last refit, `F` with half 0 as builder, `B` = base's
  picks with half 0 as builder.
- Judge, read before any game: `s-free-half1.json` (the other half of the games).
- Games (`code/draft_ab.py games`): 40,000 different games between random decks of the 3,200, the final play net's likeliest move on both sides
  (cut-down combat, as in all games the scorers come from). Expected precision +-0.9 points per comparison.
- Checked beforehand: an arm with the same drafter as base gives exactly 0.00 from every scorer; an arm of 40 Plains comes out at -50.4 +-6.2
  points in 240 games.

## Decision rule
From report 02, section 10, written 2026-12-21 21:10; the arms and `B` were added 22:49, before either drafter was trained.

| Result (points of win rate) | Meaning |
|---|---|
| F beats base by 0.8 or more, and F - B (the drafter without the builder) is above 0 | Luck in the scorer was the brake. Free games, 500,000 or more behind every scorer, are the way to feed the draft |
| F within 0.8 of base and not below L | Label games are not needed, but the reward is no longer the limit either: freeze the draft and spend the time on play |
| F loses to base by 0.8 or more, or to L by 1 or more | Killed: the free games misjudge drafted decks. Buy 300,000 label games on the newest decks per refit |

- The judge: trusted as a filter before real games if its predictions for F - base and L - base both lie within two standard errors of the games.
- If the comparison of F and base ends between "above 0" and the 0.8 mark with an interval that covers both, another 40,000 games settle it.

## Results

- Queue stopped on 2026-12-22 at 00:29 on the user's word; unfinished steps wait in their queues and resume from their files.

## Verdict


## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (the two drafters and their games; draft-F has 4 of 150 iterations) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).



## Sources
- Report `mtg/research/bridge2/02-scorer.md`.
