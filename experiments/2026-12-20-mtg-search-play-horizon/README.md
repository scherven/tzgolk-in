---
id: 2026-12-20-mtg-search-play-horizon
title: Gumbel root search on the play net — short horizons (4/10 "turns") and to-end rollouts with independent worlds
area: mtg
kind: arena
status: done
started: 2026-12-20 23:49
ended: 2026-12-21 02:27
machine: mac
asked_by: user
recorded: reconstructed (run folders search-play, search-play2, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-21-mtg-search-play-crn, 2026-12-21-mtg-phase-ai-net-vs-phase, 2026-12-21-mtg-phase-ai-deep-search]
---

## Question
The user asked: "what about just like way deeper search? does that just take too long?" Deeper search inside phase did nothing (2026-12-21-mtg-phase-ai-deep-search). Does search on top of the play net (selfplay's Gumbel root search, net rollouts for both sides) beat the net alone? If it did, it would be a teacher for expert-iteration training.

## Setup
- Code:
  - selfplay Gumbel root search with `sims/k/turns/end/same/cs` options (afe7876, 5d1239b);
  - commit cfc7a5d: fair `determinize` for mtg-play, so search no longer sees hidden cards;
  - commit 75ef633: cast-timing stats.
- Binaries `heur-lab/bin/mtg-play6` (search-play) and `mtg-play7` (search-play2).
- Env: `MTG_FORMAT=set:FDN`, `MTG_HUMAN_DECKS=bridge/decks-current.jsonl`, `MTG_DECK_MODEL=bridge/s-current.json`.
- Each step: `mtg-play arena --players 2 --threads 6`, paired deals.
- trainctl job `search-play` (`code/search-play-steps.json`): 8 steps planned; 4 finished, then paused (STOP).
- trainctl job `search-play2` (`code/search-play2-steps.json`, written by `code/make_search_play2.sh`): 3 steps.
- Nets: `bridge/nets/play-accepted-c01` (search and net) and `play-accepted-c00` (previous accepted net). The baseline is `bot:heuristic`.
- Phase-AI arm: none in these arenas, because mtg-play arena can't seat phase. Phase was compared in 2026-12-21-mtg-phase-ai-net-vs-phase.

## Decision rule
None written. Implicitly: search is worth using as a teacher if it beats the same net on the same deals by more than the CI.

## Results
Logs are in `results/`. Win rate of A.

| A | B | Deals (games) | Win |
|---|---|---|---|
| net c01 | heuristic | 200 (400) | 0.791 ±0.034 |
| net c01 | net c00 | 200 (400), seed 22 | 0.549 ±0.034 |
| search sims16 k4 turns=4 | net c01 | 150 (300) | 0.510 ±0.044 |
| search sims16 k4 turns=10 | net c01 | 150 (300) | 0.490 ±0.040 |
| search sims16 k4 end=1 | net c00 | 100 (200), seed 22 | 0.555 ±0.061 |
| net c01 (same deals) | net c00 | 100 (200), seed 22 | 0.545 ±0.048 |
| search sims16 k4 end=1 | heuristic | 60 (120) | 0.808 ±0.066 |

- Not run, because the job was paused:
  - s16t10-vs-heur (started, empty log);
  - s16t10-vs-c00;
  - s32k8t20-vs-c00;
  - s16end-vs-c00 (superseded by search-play2).
- Cost per game, 6 threads, Mac under load: to end about 33 s; 60-decision horizon about 62 s; net under 0.1 s.

## Verdict
Neutral. "turns" counts the mover's decisions, not game turns, so 10 "turns" sees less than one game turn ahead. To-end rollouts judged each of the 4 candidates on only 2–6 random worlds, which is too noisy to beat the net.

## Next
Common random numbers (the same worlds for every candidate) and more sims → 2026-12-21-mtg-search-play-crn.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` "Search on the net".
- `mtg/data.nosync/search-play{,2}/*.log` and `steps.json`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: user at 2026-12-21 04:34 UTC; job creation at 06:04 UTC.
- High confidence.
