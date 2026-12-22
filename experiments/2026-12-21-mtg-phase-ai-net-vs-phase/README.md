---
id: 2026-12-21-mtg-phase-ai-net-vs-phase
title: Bridge play net (c01) vs phase's fair AI in pods with identical heuristic drafts
area: mtg
kind: arena
status: done
started: 2026-12-21 01:54
ended: 2026-12-21 02:51
machine: mac
asked_by: user
recorded: reconstructed (run folder net-vs-phase, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; re-scored; see Sources)
related: [2026-12-21-mtg-phase-ai-noeffect, 2026-12-20-mtg-search-play-horizon, 2026-12-21-mtg-search-play-crn]
---

## Question
Is phase's AI a sound base for play, or has the bridge play net already passed it? The user had asked for "more than a bandaid", and every phase patch was neutral. The answer decided whether to keep investing in phase's player or make the net the play base.

## Setup
- trainctl job `net-vs-phase` = `lab_job.py mtg/data.nosync/net-vs-phase/steps.json` (`code/steps.json`), binary `heur-lab/bin/mtg7`, 8 threads, seed 6001:
  - net-vs-phase: `net:play=bridge/nets/play-accepted-c01*4,phase:hard:play=1:hdraft*4`, 300 rooms;
  - net-vs-phasenoeff: the same against `phase:hard:play=1:hdraft:noeffect*4`, 300 rooms.
- Both sides use the room's heuristic for draft and build: `net:play=` sets only play, and phase has `hdraft`. So decks are identical in kind.
- Scoring: `code/agentwr.py`. Also attempted per-colour with abcolour.py, which crashed (no timing seats; see the transcript).
- Phase-AI arm: phase is the opponent.

## Decision rule
None written.

## Results

| Match | Net win | Games |
|---|---|---|
| net c01 vs phase:hard (fair) | **0.539** ±0.020 | 2,386 |
| net c01 vs phase:hard:noeffect | 0.537 ±0.020 | 2,386 (re-scored 2026-12-21) |

Context from the same night (arena on bridge decks):
- net c01 vs heuristic bot: 0.791 ±0.034 (400 games);
- net c01 vs net c00: 0.549 ±0.033.

## Verdict
For play, the net has already passed phase, by about 4 points. Phase stays as the engine, a baseline (with noeffect) and a source of tactical rules.

## Next
- Recommendation: the net is the play base.
- Search on the net (2026-12-20-mtg-search-play-horizon, 2026-12-21-mtg-search-play-crn) led to expert-iteration training (the play-expert run, another agent's record).

## Sources
- `mtg/PLAY_NOTHING_REPORT.md`.
- `mtg/data.nosync/net-vs-phase/*.jsonl`. net-vs-phasenoeff was re-scored on 2026-12-21 with agentwr.py: 0.537 ±0.020, n=2,386.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, Bash results at 2026-12-21 07:23 and 07:47 UTC.
- High confidence.
