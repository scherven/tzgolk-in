---
id: 2026-12-21-mtg-lab-scorer-arms
title: How good is the draft reward (linear deck scorer)? bridge2 study 02 and its four-arm deck test
area: mtg
kind: analysis
status: done
started: 2026-12-21 18:20
ended: 2026-12-22 00:20
machine: mac
asked_by: user
recorded: reconstructed (mtg/research/bridge2/02-scorer.md draft, lab queue step files; see Sources)
related: [2026-12-21-mtg-lab-forensics-games]
---

## Question
Is the linear deck scorer S (draft reward = S*(pool)) good enough, were purpose-made label games needed, and does a "free" scorer
fitted on the play run's own games make better decks? Part of the user's 2026-12-21 18:06 local request (session c33f5133): "how can
we keep feeding feedback between each part of the process so that it can learn as much as possible?"

## Setup
- Code (uncommitted when recorded; snapshots in `code/`): `mtg/tools/scorer_data.py`, `scorer_free.py`, `scorer_models.py`,
  `scorer_bodies.py`; queue step script `chase.py` (from the other session's scratchpad
  `/private/tmp/claude-501/s/742755005323/scratchpad/chase.py`). Data and intermediate fits: `mtg/data.nosync/lab/bridge2-scorer/`.
- Queue steps (`code/queue-steps/`): `cpu/045-scorer-0-chase` (re-plays of the drafter gates; its step JSON was deleted from the
  queue by its owner after ~20:50, never ran), `cpu/045-scorer-arms4-1..6` (one run of 30,000 distinct games in 5,000-game pieces:
  c08 argmax `bridge2-scorer/deep/c08-argmax.safetensors`, decks `bridge2-scorer/deep/arms4.jsonl`, FDN, seed 80).
- Arms (4,608 decks, four equal arms): A final drafter's 1,152 decks as built; B the same with the weakest spell swapped for a basic
  land; C 1,152 decks of the cycle-0 drafter; D A's pools rebuilt by the free-label scorer (`s-pooled.json`).
  No phase-AI arm.

## Decision rule
Written 19:48 local, last changed 20:45 (arms B, D added), before any game:
- A vs C: <= 0.48 with interval below 0.49 => the drafter went backwards after its first step; >= 0.49 => free labels misjudge new decks.
- D vs A: >= +1 point with interval above 0 => use the free-label scorer; <= 0 => free labels don't help; between => open.
- B vs A: >= +1.5 with interval above 0 => last refit's land weights are wrong and the 16-17 land limit costs strength; <= 0 => free
  labels overrate lands.
- Inside A: if S's correlation with true strength within the same packs is < 0.8 the scorer limits the draft; if the true spread
  within packs < 3 points, better rewards aren't worth much.
- Gates: the scorer that ranks the two rejected drafters (0.477, 0.459) below the accepted one is the one to use.
Predictions (A vs C / B vs A / D vs A): free labels 0.462 / 0.524 / 0.519; last refit 0.493 / 0.490 / 0.490; s0 0.449 / 0.506 / 0.516.

## Results
From existing data (draft report, 95% intervals):
- Linear scorer vs true deck strength on 6,000 unseen ordinary decks: r = 0.978 [0.972, 0.981]; pairs/DeepSets reach 0.984.
- "2.4 points better than a coin" was a unit slip: it is 0.024 nats.
- Trained drafter's own decks: true spread 6.2 points [5.2, 7.1] vs 10.2 for ordinary decks; ceiling gain 0.0158 nats.
  On them: 17Lands 0.0040 (r 0.50), s0 0.0088 (r 0.73), last refit 0.0128 (r 0.87).
- Free scorer from the play layer's own games predicts as well as the label-game scorer; saves 82 of 250 minutes per cycle.
- The four-arm game test (30,000 games, 29,995 decided, ended 2026-12-22 00:20; `code/arms4_an.py`, `results/arms4_an.out`):

| Comparison | Real games | Free labels said | Last refit said | By the rule |
|---|---|---|---|---|
| A vs C: final drafter vs the drafter after cycle 0 | **0.472 ±0.013** | 0.461 | 0.494 | at 0.48 or less, interval below 0.49: **the drafter went backwards** |
| D vs A: A's pools, built by the free-label scorer | **0.513 ±0.011** | 0.520 | 0.490 | +1 or more, interval above 0: **use the free-label scorer** |
| B vs A: one more basic land | 0.511 ±0.011 | 0.524 | 0.490 | below +1.5: open |
| D vs C (no rule set) | 0.485 ±0.012 | 0.481 | 0.484 | the better builder wins back about half |

  - Lands, split after the fact: 16 to 17 lands +0.1 ±1.9 points, 17 to 18 lands +1.8 ±1.5.
  - Decks from the same packs (final drafter): true spread 4.4 points [3.2, 5.4]. Correlation with it: last refit 0.95 [0.81, 1.21], free labels
    0.86 [0.73, 1.12], s0 0.83, 17Lands 0.52. All of our scorers are above the 0.8 mark, but the intervals reach below it, except the last refit's.
  - So inside one drafter's decks the last refit ranks well. It misses the shared error: it said the final decks were level with cycle 0's.
- Limits: A and C have different packs and builders (A the last refit, C the scorer of its time), so A vs C compares drafter and builder
  together. C are drafts from the label games. All games are the cut-down combat, played by c08.
- The gates question stays open: its step was dropped before it ran.

## Verdict
The linear scorer is good enough on ordinary decks; the error that hurts is shared across a cycle and exploited by the drafter.
Label games were not needed.

By the rules: the final drafter's decks are 2.8 points worse than those of the drafter after cycle 0, and the thin refits steered it there without
noticing. The free-label scorer saw it, and it builds better decks from the same pools (+1.3 points). One more land: open.

## Next
Use the free-label scorer in the next run. Before its draft stage, let the cycle-0 drafter and the final one draft the same packs with the same
builder: the better one is the start. `2026-12-21-mtg-draft-free-labels` tests the free-label scorer as a reward.

## Sources
- Certain: step JSON in `mtg/data.nosync/lab/queue/cpu/045-scorer-*` (copied before `045-scorer-0-chase.json` was removed).
- Numbers and rules: `mtg/research/bridge2/02-scorer.md` (untracked draft of 20:53). Inline analysis commands of the scorer agent
  were not reconstructed.
