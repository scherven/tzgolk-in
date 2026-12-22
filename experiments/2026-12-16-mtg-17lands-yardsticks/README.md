---
id: 2026-12-16-mtg-17lands-yardsticks
title: What 17Lands data exists, and FDN human reference numbers (ATA, GIH WR, colours, curve, turns, play/draw) as yardsticks
area: mtg
kind: analysis
status: done
started: 2026-12-16 13:38
ended: 2026-12-16 22:34
machine: mac
asked_by: user
recorded: reconstructed (human_reference.py, fdn-17l-reference.json, sessions 4a81ad7f and cf083d75; see Sources)
related: [2026-12-16-mtg-fdn-pick-pretrain, 2026-12-19-mtg-text-fit-17l, 2026-12-17-mtg-deck-model-check]
---

## Question
"How much data can we get from 17lands? Can we see gameplay data or draft data? What stats can we get about cards and formats? Be careful
with getting ratelimited" (2026-12-16 13:38 local), then "Yeah download as much data as we can for those" (13:53). And: what are human
reference numbers for FDN so our agents' drafting, decks and games can be compared side by side (dashboard 17Lands page)?

## Setup
- Survey: 17Lands public data page, metric definitions and guidelines read in the browser; file sizes by header-only requests. Bulk files
  only (CC BY 4.0, separate file host); the rate-limited card-stats API never used.
- Download: draft/game/replay files for FDN, DSK, KTK (all formats) and KHM game data, 2.2 GB, in `mtg/data.nosync/17lands/` (not copied).
- Code: commit `c8cba5b` `mtg/tools/human_reference.py --set FDN` → `mtg/data.nosync/human/fdn-17l-reference.json` (descriptive only, never
  trained on). The FDN importer/split for pick pretraining is recorded in 2026-12-16-mtg-fdn-pick-pretrain.

## Decision rule
none set (yardstick construction).

## Results
- Availability: Arena sets only. FDN/DSK/KTK have draft, game and replay data; KHM game only; M10/ISD/ROE/RTR none. Replay = per-turn
  summaries, not replayable logs. Index of 37 sets (KHM 2021 onward + Powered Cube) saved later as `results/17lands-datasets-index.json`.
- FDN PremierDraft reference (`fdn-17l-reference.json`): 132,431 drafts, 5.53M picks, 791,159 games, 168,465 decks; mean 9.31 turns (the
  17Lands user's own turns); win on play 0.556, on draw 0.535; mulligans 12.0%; mean lands 16.78 (17 lands in 76%); per-card ATA, P1P1
  rate, GIH WR, deck rate; per-colour-pair deck share and win.
- User caught an apparent inconsistency ("if win on the play is 0.556 on 17l then win on the draw can't be 0.535", 2026-12-17 17:08): both
  rates are from the 17Lands user's side only (users win ~55%), so they need not sum to 1; the comparable quantity is the play-draw gap
  (17Lands ~2 points vs ~8 for `mac-play-dense`). Our "turns" counted both players; halved after the fix → our games ~7.6 turns per player
  vs 9.3 for humans.

## Verdict
17Lands gives rich human draft/deck/game yardsticks for recent Arena sets only; nothing for pre-2021 sets. The reference numbers are valid
when read per-side; the dashboard now labels this.

## Next
- Used by: pick pretraining, deck-model check, game-length check (our games ~2 turns shorter than humans'), text_fit17l and card2vec probes.
- Rule kept throughout: 17Lands only as a yardstick, never a training target for agents (except the explicit curiosity checks).
- Do not compare 17Lands play/draw win rates to our two-seat rates directly.

## Sources
- Certain: `mtg/tools/human_reference.py` (commit `c8cba5b`, 2026-12-16 22:34), `mtg/data.nosync/human/fdn-17l-reference.json` (made
  22:28), `mtg/data.nosync/17lands/datasets.json`.
- Transcripts: `4a81ad7f…jsonl` (user 18:38/18:53 UTC 2026-12-16; survey report 18:39 UTC; availability answer 2026-12-22 00:53 UTC) and
  `cf083d75-4a5b-4b8b-9fba-f87b52ad57a2.jsonl` (user 2026-12-17 22:08 UTC, reply 22:11 UTC). Local = UTC−5.
- Confidence: high.
