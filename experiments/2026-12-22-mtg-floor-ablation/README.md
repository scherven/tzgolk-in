---
id: 2026-12-22-mtg-floor-ablation
title: mtg floor ablation (which floor rules change the play-steps net's results)
area: mtg
kind: test
status: done
started: 2026-12-22
ended: 2026-12-22
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-rules-floor]
---

## Question

Why does the floor around the play-steps net (i00080) not beat the plain net
(48.7% +- 2.2 in 2026-12-22-mtg-rules-floor), when the plain net misses a land
drop on 13% of turns and cancels 5.5 casts a game? Which rules help, which
hurt, which do nothing?

Prior look (code/overrides.py on floor-final netfloor-net-HH, the plain net's
missed:/broke: notes): the common ones are late (land misses 92% after turn
5, cancels 98%) and come in games the net scores *better* in (longer games);
the ones in losing games (unused_mana 0.36, harmful 0.24, swing_back 0.22,
survive 0.00) are rare (<0.3 a game). Correlation only: hence this test.


## Setup

Binary: iter build of f41671a (floor explores on a sampled world, not
phase's viewer projection, opponent choices taken adversarially;
MTG_FLOOR_OFF=rule,rule switches rules off), copied
to runs/floor-ablate/bin. trainctl job `floor-ablate` (code/ablate-steps.json):
net i00080 (+combat=1) with the floor vs the plain net, human decks both
sides, 2000 untraced games per variant, seed 5000, 14 threads:
full; net-vs-net (control, no floor); off-cancel; off-land (land, land_first,
land_colour); off-idle (idle_step); off-unused (unused_mana); off-nothing
(does_nothing, harmful); off-combat (lethal_attack, swing_back, survive);
off-opening (play_first, keep, mulligan).


## Decision rule

s.e. ~1.1 points per variant. A rule group whose removal moves the score by
more than 3 points (about 2 s.e. of the difference) from `full` matters: up
means the rule hurts the net, down means it helps. Within 3 points: no
measurable effect. The control must be within 3 points of 50%.


## Results

trainctl job floor-ablate, 2000 games each, s.e. 1.1 (score of the first
agent, net+floor unless noted; runs/floor-ablate/games/*.log):

| variant | score | secs |
|---|---|---|
| full | 0.5045 | 132 |
| net-vs-net (control, no floor) | 0.4965 | 81 |
| off-cancel | 0.5275 | 1323 |
| off-land | 0.5048 | 131 |
| off-idle | 0.4928 | 133 |
| off-unused | 0.5140 | 133 |
| off-nothing | 0.4945 | 130 |
| off-combat | 0.4975 | 131 |
| off-opening | 0.4948 | 134 |

A first run on f41671a's parent (floor without adversarial opponent
choices) was stopped after `full` and discarded.

## Verdict

No rule group moves the score by 3 points from `full` (largest: off-cancel
+2.3, off-unused +1.0, within noise), and full vs the control is +0.8 +- 1.6.
The floor neither helps nor hurts the play-steps net: what it fixes (late
land drops, cancels used as undo, idle-step activity) costs that net
nothing, and the costly mistakes are too rare to show in 2000 games. The
cancel rule is still needed for speed: without it the net's cast/cancel
loops make games 10x slower.

## Next

The floor's value is in training (fewer, real decisions for the net) and
against weaker players, not as a patch on i00080. Train a mode-4 net.

## Sources

