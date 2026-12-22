---
id: 2026-12-17-mtg-search-draft-17l-sims
title: Draft search with the 17Lands deck model at 8 / 32 / 128 sims, judged in real games
area: mtg
kind: test
status: done
started: 2026-12-17 15:24
ended: 2026-12-17 18:06
machine: mac
asked_by: user
recorded: reconstructed (run folders, eval_battery logs, session transcript 4a81ad7f; see Sources)
related: [2026-12-19-mtg-heur-drafting-arms]
---

## Question
Does Gumbel search at pick time (pretrained pick net as rollout policy, the 17Lands-fitted deck model as scorer) make decks that win real games, and does the gain grow with more sims? It was question 2 of the 36-hour "learned scorer + search" plan. The user had asked for "ultimate strength, not ease or anything short-term" after RL on the 17Lands deck model made decks that lost real games. If more sims raised the predicted gain but not the real one, the 17Lands scorer was the bottleneck and a scorer fitted on our own games was needed.

## Setup
- Code:
  - commit 902bd59: `mtg/tools/draft_eval.py`, the real-games test, and the plan `reports/Draft scorer and search plan 2026-12-17.md`;
  - commit 07c6768: draft search with `DraftGame::determinize`;
  - commit 60a7b1d: `mtg/tools/eval_battery.py`, which runs a list of draft_eval arms as one trainctl job.
- Uncommitted: `code/search-eval.sh`, the first plain background run before the trainctl job. Also `code/arms.json`, the job's arm list, copied from `mtg/data.nosync/search-eval/arms.json`.
- Commands:
  - smoke test (25 deals, 8 players): `mtg/data.nosync/search-smoke/sims{8,32}.json`;
  - then trainctl job `mac-search-eval` = `eval_battery.py mtg/data.nosync/search-eval/arms.json`.
- Arms:
  - `search:PRE@sims={8,32,128},k=4,end=1,same=1,norm=0.02` with PRE = `mtg/data.nosync/pretrain/fdn-pick/net.safetensors`;
  - `bot:heuristic` as a card-ratings drafter;
  - each with `--play-deals 12000`.
- Scorer: `MTG_DECK_MODEL=mtg/data.nosync/human/fdn-deck-model.json` (the 17Lands deck model).
- Judge: play net `mtg/data.nosync/runs/mac-play-dense/nets/i00120.safetensors`. It plays the arm's deck against the pretrained drafter's decks.
- Leak: search sees the other seats' real pools. `MTG_SEARCH_HIDE_POOLS` (2e959ee) came after these arms.
- Scale: about 12,000 judged games per arm, ±1.3 points. About 43 min per arm, and 79 min for 128 sims.
- Phase-AI baseline arm: none. The standing rule only started on 2026-12-18.

## Decision rule
From the plan: if more search raises the predicted gain but not the real win rate, the scorer is being gamed, and search must wait for a scorer refit on our own games. Only a gain that grows with sims in real games counts.

## Results
Arm's real win rate in mixed games against the pretrained drafter's decks, with the 17Lands model's predicted margin. Files are in `results/`.

| Arm | Predicted margin | Real win rate (95% CI) | Games |
|---|---|---|---|
| search 8 sims | +0.038 | 0.467 ±0.013 | 6,023 mixed |
| search 32 sims | +0.060 | 0.466 ±0.013 | 6,017 mixed |
| search 128 sims | +0.070 | 0.471 ±0.013 | 6,024 mixed |
| heuristic drafter | −0.095 | 0.511 ±0.013 | 6,020 mixed |

Smoke test (25 deals, 8-player rooms, search vs the plain pick net): 8 sims won 0.41 ±0.08 and 32 sims won 0.54 ±0.09. Too small to read.

## Verdict
Clear failure of the 17Lands scorer, not of search. More sims raised the predicted gain (+0.038 → +0.070). Real decks still lost about 53% of their games at every budget. The heuristic drafter, which the scorer rates worst, won the most. This is the same failure RL had on the 17Lands model.

## Next
- Led to the bridge run's own scorer S. With S, search at 8 and 32 sims reached 64.9% and 67.7% real (bridge E3, reported 2026-12-18; not this agent's record).
- Don't search or train against the 17Lands deck model again as a target.

## Sources
- Certain, from logs:
  - `mtg/data.nosync/search-eval/*/result.json`;
  - `mtg/data.nosync/runs/mac-search-eval/{config.json,log.jsonl,status.json}`;
  - `mtg/data.nosync/search-smoke/*.json`.
- The why: session transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-17 20:05–21:40 UTC. The user said: "The goal is ultimate strength, not ease or anything short-term".
- The 128-sim interpretation is from the assistant message of 2026-12-18 18:18 UTC in the same transcript.
- High confidence.

- Merged from the duplicate record `2026-12-17-mtg-search-draft-17l` (written by another backfill agent): its extra code/results files were copied here and its README was folded into this one; see git history (commit before this merge) for its text.
