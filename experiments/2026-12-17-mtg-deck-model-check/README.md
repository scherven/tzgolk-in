---
id: 2026-12-17-mtg-deck-model-check
title: Audit of the 17Lands deck model used as the draft reward, and the reward fix
area: mtg
kind: audit
status: done
started: 2026-12-17 09:42
ended: 2026-12-17 10:00
machine: mac
asked_by: user
recorded: reconstructed (scratch scripts and session transcript)
related: [2026-12-16-mtg-fdn-draft-1, 2026-12-17-mtg-draft-reward-ab]
---

## Question
Does the 17Lands deck-strength model (the draft reward) agree with real results, and is it what fdn-draft-1 learned to exploit? The user: "check the deck model against 17lands" (09:42), then "fix the reward...I don't necessarily want a manual pull towards the human data yet....do we have to train draft => play and get that actual reward?" (09:51).

## Setup
- Code: uncommitted checks in `code/`: `deckcheck.py` (model score vs held-out 17Lands games: deciles, AUC, colour bonus), `rlcheck.py` (scores the run's own drafted decks against the human field), `v2check.py` (checks the refitted shape model v2 and the human-range builder). The fix itself is committed: d1aec5e.
- Inputs: 146,651 held-out 17Lands games, `mtg/data.nosync/human/fdn-deck-model.cache.npz`, 800 decks from fdn-draft-1 at four points.

## Decision rule
none set.

## Results
- Ranking: win rate rises with model score, 44.6% (lowest tenth) to 64.2% (highest). Card values vs GIH WR: Spearman 0.82 (263 cards); vs pick order 0.76. AUC 0.564 (score) vs 0.580 (drafter skill alone).
- First claim, later corrected: "one-colour bonus overrated ~4×". After controlling for card quality, predicted 59.3% vs actual 58.2% for one-colour decks: about right.
- Real flaw: the model and its greedy builder ignored curve, creature count and land count; it rated almost every RL deck above 90% of human decks.
- In the run: model's expected win vs human decks 62.5% → 64.0%; one-colour decks 9% → 14%; card part +0.435 → +0.477. Human-pick agreement fell 66% → 44% for that 1.5 points.
- Fix (d1aec5e): shape terms (creatures, ≤2 MV, ≥5 MV, lands) and a builder held to the 96% human range (10–19 creatures, 6–15 cheap, ≤7 expensive, 16–17 lands); off-colour gain lands no longer count. On the overnight pools: 15 creatures / 16 lands (was 13 / 19); one-colour 14% → 5%. Old model kept as `fdn-deck-model.v1.json`.

## Verdict
The deck model ranks human decks correctly, but as an optimisation target it rewarded unplayable piles. The shape-aware model (v2) became the FDN default. The penalty size outside the human range is a hand-set number, not fitted.

## Next
`2026-12-17-mtg-draft-reward-ab` (old vs new model, plus Mac arms). Note: the Mac's model file was silently replaced by the old one between 10:00 and 10:16 and had to be refit; check the deck-model file before any draft run.

## Sources
- Scripts in `code/` (from `experiments/recovered/scratch/619014157578/scratchpad/`).
- Transcript `4a81ad7f-…jsonl`: user 09:42 and 09:51; assistant 09:43, 10:00, 10:17 local.
- Confidence: medium-high. Numbers are from the assistant's reports of these scripts; the scripts' exact invocation is not logged.
