---
id: 2026-12-17-mtg-heur-play-h2h-dense
title: Head-to-head arenas for the mac-play-dense play net (vs heuristic bot, critic-t1, night1, own i60)
area: mtg
kind: arena
status: done
started: 2026-12-17 13:26
ended: 2026-12-17 14:23
machine: mac
asked_by: user
recorded: reconstructed (mtg/data.nosync/play-h2h result files, session transcript 4a81ad7f; see Sources)
related: [2026-12-17-mtg-critic-study, 2026-12-17-mtg-play-ab3-dense-gae08]
---

## Question
Is the play net trained with the new small dense critic (`--critic-dense 64 --value-detach`, run `mac-play-dense`) stronger than the earlier play runs and the heuristic bot? The user asked: "try some different ones here, try to wrap up in 4 hours". This decided whether the dense critic became the default play setting and which net would label the scorer games.

## Setup
- Code: release `mtg-play arena`. The commands are inline in the transcript, not committed. Two `nohup` loops at 2026-12-17 18:26 and 19:21 UTC, quoted under Sources.
- Env:
  - `MTG_FORMAT=set:FDN`;
  - `MTG_DECK_MODEL=mtg/data.nosync/human/fdn-deck-model.json`;
  - `MTG_HUMAN_DECKS=mtg/data.nosync/human/fdn-decks.jsonl`;
  - `MTG_HUMAN_POOLS=mtg/data.nosync/human/fdn-pools.jsonl`.
- Each pairing: `arena --deals 1000 --players 2 --threads 4|5 --seed 31|41`, both seat orders, so 2,000 games.
- Nets:
  - `runs/mac-play-dense/nets/i00060` and `i00120`;
  - `runs/fdn-play-critic-t1/nets/i00060`;
  - `runs/fdn-play-night1/nets/i00135`.
- Baseline: `bot:heuristic`. No phase-AI arm (the rule started 2026-12-18).

## Decision rule
None set explicitly. The implicit rule: the dense-critic net becomes the default if it beats the other runs and the heuristic.

## Results
2,000 games per pairing; win rate of A, with the 95% CI. Files are in `results/`.

| A | B | Win | Margin |
|---|---|---|---|
| dense i60 | heuristic bot | 0.661 ±0.018 | +0.65 |
| dense i60 | critic-t1 i60 (PC) | 0.613 ±0.017 | +0.45 |
| dense i60 | night1 i135 (PC) | 0.631 ±0.017 | +0.52 |
| dense i120 | heuristic bot | 0.685 ±0.018 | +0.74 |
| dense i120 | dense i60 | 0.542 ±0.017 | +0.17 |

## Verdict
The dense critic gave the strongest play net at that time, and it kept improving from iteration 60 to 120. The PC confirmed it on another seed: 68.5% vs heuristic, and 71.5% with λ 0.8. The default became `--value-detach --critic-dense 64 --gae 0.8`.

## Next
- mac-play-dense i120 became the judge net for the draft real-games tests (2026-12-17-mtg-search-draft-17l-sims).
- The PC's λ 0.8 net labelled the scorer games.

## Sources
- Certain: `mtg/data.nosync/play-h2h/*.json` (copied to `results/`).
- Commands and why: transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`.
  - Bash calls at 2026-12-17 18:26 and 19:21 UTC; outline:
    `B arena --a net:mac-play-dense/i00060 --b {bot:heuristic | net:critic-t1/i00060 | net:night1/i00135} --deals 1000 --players 2 --threads 4 --seed 31 --quiet`.
  - The summary is in the assistant message of 20:03 UTC.
- The training run itself belongs to the training-runs records.
