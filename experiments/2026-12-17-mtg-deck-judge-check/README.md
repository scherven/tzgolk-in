---
id: 2026-12-17-mtg-deck-judge-check
title: Deck judge check - the same drafted decks replayed under three play judges
area: mtg
kind: test
status: done
started: 2026-12-17 23:44
ended: 2026-12-18 01:23
machine: mac
asked_by: user
recorded: reconstructed (mac-program judge results, transcript)
related: [2026-12-17-mtg-search-draft-17l, 2026-12-17-mtg-play-ladder, 2026-12-18-mtg-bridge-phase0]
---

## Question
Did search-drafted decks lose only because of the judge (mac-play-dense)? Does deck quality depend on who plays the deck? Steps 2–4 of the Mac program ("Run 24 hours of experiments…", 23:23).

## Setup
- Code: `mtg/tools/eval_battery.py` (60a7b1d), `draft_eval.py`. Configs `results/judge-{bot,night1,gae08}.json`.
- Arms (one seat vs the pretrained drafter, 12,000 play deals): 17Lands-model search at sims 8/32/128 and the heuristic drafter. Judges: heuristic bot, night1 i135, gae08 i60 (both seats).
- Per-arm results in `results/<judge>-<arm>.json`.

## Decision rule
none set.

## Results
Deck win rate vs pretrained-drafter decks (±0.013):

| decks | judge: bot | judge: night1 | judge: gae08 |
|---|---|---|---|
| search, 8 sims | 0.453 | 0.481 | 0.476 |
| search, 32 sims | 0.437 | 0.470 | 0.490 |
| search, 128 sims | 0.423 | 0.480 | 0.481 |
| heuristic drafter | 0.646 | 0.584 | 0.505 |

## Verdict
Search decks lose under every judge, so the 17Lands model is a bad target, not just a judge artefact. Deck quality depends on the player: the heuristic drafter's creature piles win 65% with the bot playing and 51% with gae08. Draft quality must be labelled with the strongest play net, and labels go stale when it improves.

## Next
Lesson "What a good deck is depends on who plays it" (`TRAINING_LESSONS.md`). Its decks became the E2 test set for S0 (`2026-12-18-mtg-bridge-phase0`).

## Sources
- `mtg/data.nosync/mac-program/judge/*/*/result.json`, `runs/mac-program/log.jsonl`.
- Transcript `cf083d75-…jsonl` assistant 12-18 09:39 local.
- Confidence: high.
