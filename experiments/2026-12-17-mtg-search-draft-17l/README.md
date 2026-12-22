---
id: 2026-12-17-mtg-search-draft-17l
title: Draft search against the 17Lands deck model, judged by real games
area: mtg
kind: test
status: done
started: 2026-12-17 15:40
ended: 2026-12-17 18:06
machine: mac
asked_by: user
recorded: reconstructed (data folders, uncommitted scripts, committed plan, session transcripts)
related: [2026-12-17-mtg-draft-reward-ab, 2026-12-17-mtg-deck-judge-check, 2026-12-18-mtg-bridge-phase0]
---

## Question
Does picking by search (rollouts of the pretrained pick net, scored by the 17Lands deck model) beat the pretrained drafter in real games, and does it grow with more simulations? From the user's 36-hour request: "The goal is ultimate strength… Propose a test that we can run across the Mac and PC for the next, say, 36 hours" (15:08); plan in `reports/Draft scorer and search plan 2026-12-17.md`.

## Setup
- Code: `DraftGame::determinize`, `mtg/tools/draft_eval.py` (902bd59), `mtg/tools/eval_battery.py` (60a7b1d), commit 07c6768 and next.
- Smoke: `mtg/data.nosync/search-smoke/` (sims 8 and 32; `results/sims8.json`, `results/sims32.json`).
- First driver `code/search-eval.sh` (plain shell loop), replaced by the trainctl job `mac-search-eval` running `eval_battery.py` on `code/arms.json`.
- Arms: `search:PRE@sims={8,32,128},k=4,end=1,same=1,norm=0.02` and `bot:heuristic`, one seat vs the pretrained drafter, 12,000 play deals; judge `mac-play-dense` i00120. `MTG_DECK_MODEL` = 17Lands v2 model.
- Search saw other seats' true pools (the known leak).
- Proxy check after the fact: `code/proxy_check_an.py` (per-deck correlation and calibration of the model's score against real win rates).

## Decision rule
From the plan: "Real games are the verdict… Results always show predicted next to real."

## Results

| arm | predicted margin | real win vs pretrained decks (±0.013) |
|---|---|---|
| sims 8 | +0.038 | 0.467 |
| sims 32 | +0.060 | 0.466 |
| sims 128 | +0.070 | 0.471 |
| heuristic drafter | −0.095 | 0.511 |

Proxy check: per-deck correlation of the 17Lands score with real win rate 0.05–0.14; about 3× overconfident (+0.5 score difference predicted 62%, real 55%). Search favoured Elves, nonbasic lands and fewer creatures.

## Verdict
Search drafting against the 17Lands model loses real games at every budget, and more search does not help: the model is a bad target for our player. The heuristic drafter, rated worst by the model, does best.

## Next
Re-judged under three judges (`2026-12-17-mtg-deck-judge-check`). Lesson in `TRAINING_LESSONS.md` ("Validate a proxy against real outcomes before optimising it"). Search against our own scorer S0 then won (`2026-12-18-mtg-bridge-phase0`, E3).

## Sources
- `mtg/data.nosync/search-eval/` (per-arm result.json copied to `results/`), `runs/mac-search-eval/`, `search-eval.sh`, `search-smoke/`.
- `code/proxy_check_an.py` from `experiments/recovered/scratch/206007633408/scratchpad/se/an.py`.
- Transcript `cf083d75-…jsonl` assistant 12-18 10:28 local (proxy numbers, as reported in TRAINING_LESSONS).
- Confidence: high for win rates; the start time is the smoke test's (approximate).
