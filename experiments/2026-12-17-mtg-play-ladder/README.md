---
id: 2026-12-17-mtg-play-ladder
title: Play ladder - every FDN play net ranked on one yardstick
area: mtg
kind: arena
status: done
started: 2026-12-17 23:28
ended: 2026-12-17 23:44
machine: mac
asked_by: user
recorded: reconstructed (mac-program files, ladder report, transcript)
related: [2026-12-17-mtg-critic-fix-ab, 2026-12-17-mtg-play-ab3-dense-gae08, 2026-12-17-mtg-deck-judge-check, 2026-12-17-mtg-scorer-data-gen]
---

## Question
Which play net is actually best? Each run had its own "vs bot" eval setup, so runs could not be ranked. Step 1 of the Mac program the user asked for: "Run 24 hours of experiments or training, whatever you think will be most informative" (23:23).

## Setup
- Code: `mtg/tools/play_ladder.py`, `selfplay/tools/job_chain.py` (87dab1f). Chain `results/mac-program-chain.json`, trainctl job `mac-program`.
- Players (`results/ladder.json`): bot, untrained (mac-play-dense i0), mac-play-dense i120, night1 i135, critic-t1/ab2-base/ab2-detach/ab2-reinforce/ab3-dense/ab3-gae08 i60.
- 500 deals per pair, both seats, FDN human decks.

## Decision rule
none set.

## Results
(`results/ladder.md`)

| player | Elo | mean win | vs bot |
|---|---|---|---|
| ab3-gae08 | 161 | 0.699 | 0.72 |
| ab3-dense | 135 | 0.667 | 0.69 |
| mac-play-dense | 127 | 0.655 | 0.68 |
| ab2-detach | 78 | 0.589 | 0.61 |
| critic-t1 | 29 | 0.522 | 0.53 |
| night1 | 20 | 0.510 | 0.51 |
| ab2-base | 4 | 0.488 | 0.52 |
| bot | 0 | 0.482 | – |
| ab2-reinforce | −74 | 0.386 | 0.40 |
| untrained | −1067 | 0.002 | 0.01 |

## Verdict
gae08 (dense critic, λ 0.8) is the best play net; reinforce is worse than the bot. A 15-minute ladder ranked ten nets that their own evals could not.

## Next
gae08 i60 became the start of the bridge run's play layer. "One shared yardstick" added to `TRAINING_LESSONS.md`.

## Sources
- `mtg/data.nosync/mac-program/{ladder.json,ladder/ladder.md}`, `runs/mac-program/log.jsonl`.
- Transcript `cf083d75-…jsonl`: user 23:23 local; assistant 12-18 09:39.
- Confidence: high.
