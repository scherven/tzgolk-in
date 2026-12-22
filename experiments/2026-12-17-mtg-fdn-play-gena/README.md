---
id: 2026-12-17-mtg-fdn-play-gena
title: Long play run from gae08 on scorer-generated decks (fdn-play-gena)
area: mtg
kind: run
status: stopped
started: 2026-12-17 15:58
ended: 2026-12-18 11:20
machine: pc
asked_by: user
recorded: reconstructed (run mirror config, session transcripts, TRAINING_LESSONS)
related: [2026-12-17-mtg-play-ab3-dense-gae08, 2026-12-17-mtg-scorer-data-gen, 2026-12-17-mtg-play-ladder, 2026-12-18-mtg-bridge-run]
---

## Question
Does long PPO from the best net (gae08) on decks drafted by our own drafters keep improving play? It was the 36-hour plan's "part-time play training" ("Continue fdn-ab3-dense-gae08 as a new run… so it learns to play drafted decks").

## Setup
- Code: ppo.py with `--value-window 20 --value-holdout 0.1 --value-detach --critic-dense 64 --gae 0.8`.
- Run `fdn-play-gena` (PC, seed 4, 4 threads, CUDA, 1,000 iterations planned, eval every 50 with 200 deals), init `runs/fdn-ab3-dense-gae08/state.pt`, `MTG_HUMAN_DECKS = scorer/gen-a-decks.jsonl`. Config and env in `results/`.
- The Mac mirror only holds iteration 1; numbers below are from the session reports.

## Decision rule
none set (the missing stopping rule is the lesson this run produced).

## Results

| iteration | vs heuristic (±0.035) | vs own past net |
|---|---|---|
| 50 | 0.74 | 0.53 (i30) |
| 100 | 0.77 | 0.535 (i30) |
| 150 | 0.77 | 0.51 (i100) |
| 250 | 0.77 | 0.53 (i100) |
| 400 | 0.81 | 0.53 (i300) |
| 550 | 0.79 | 0.48 (i300) |

Critic EV ≈ 0.39, held-out ≈ 0.40; parity ≈ 3e-5. ~115 s/iteration. The Mac could not be added as a helper (the PC session's permission check refused the helper file, per the user's earlier "no Mac helper" rule for the night run).

## Verdict
Flat against its own past net from about iteration 300; the "vs bot" creep (0.74 → 0.79) could not be compared with other runs' evals. Stopped by the user ("let's stop gena and add our lessons", 12-18 11:17) at about iteration 560.

## Next
Lessons in `TRAINING_LESSONS.md` ("Every long run has a stopping rule in its config", "One shared yardstick"). gena was never put on the ladder or the game-length check. Superseded by `bridge-play` (`2026-12-18-mtg-bridge-run`).

## Sources
- `mtg/data.nosync/runs/fdn-play-gena/` (config.json, env.json; log has 1 row).
- Transcript `cf083d75-…jsonl`: assistant 12-17 22:20 and 12-18 09:39, 10:28; user 12-18 11:17 local.
- Confidence: medium; eval numbers are transcript-only, end time is the stop request (exact stop iteration unknown).
