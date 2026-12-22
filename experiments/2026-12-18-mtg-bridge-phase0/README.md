---
id: 2026-12-18-mtg-bridge-phase0
title: Bridge run Phase 0 - cheap gates E1-E8 before the joint draft/build/play loop
area: mtg
kind: test
status: done
started: 2026-12-18 11:23
ended: 2026-12-18 13:21
machine: both
asked_by: user
recorded: reconstructed (BRIDGE_RUN.md, job folders, scratch script, transcripts)
related: [2026-12-17-mtg-scorer-data-gen, 2026-12-17-mtg-deck-judge-check, 2026-12-18-mtg-draft-search-noleak, 2026-12-18-mtg-bridge-run]
---

## Question
Before a 68-hour joint run where draft is rewarded by a scorer fitted on our own games: is that scorer good, does optimising it give real wins (Goodhart), and does the cycle driver work? The user: "start a run that bridges everything… making sure that we run any cheap experiments first, and have checks along the way" (11:17); "stop the jobs now and start the plan" (11:23).

## Setup
- Code: `mtg/tools/bridge.py` (6e212a2, dry-run fixes 9ef50a7), `scorer_fit.py`, `eval_battery.py`; uncommitted `code/e2.py` (E2: S0 and 17Lands predictions vs the judge-check decks' real results).
- E1: S0 = `scorer_fit.py` on the Mac's 71 gen-a-mac batches, C 0.1 (`results/s0.report.json`).
- E3: trainctl job `bridge-e3` (`results/e3.json`): draft search with `MTG_DECK_MODEL=bridge/s0.json` at sims 8/32/128 + heuristic, judge gae08 i60, 12,000 deals each. Search still leaked other seats' pools.
- E7: timing of draft PPO (Mac) and play PPO (PC) and a label batch.
- E8: `bridge-dry` (`results/bridge-dry-runconfig.json`, `results/bridge-dry-ppo.out`): one whole cycle at small size.

## Decision rule
Set in `mtg/BRIDGE_RUN.md` before running: E2 fail → add judge-check decks to the fit; **E3: S-new decks must win ≥ 0.52, else plan B**; E4 ≥ 0.50 vs heuristic decks and predicted − real ≤ 0.05; E6 ≥ 0.52 → build net; E8 must finish cleanly.

## Results
- E1 passed: S0 held-out AUC 0.658 vs 17Lands 0.555 (89,496 games).
- E2 passed: S0 predicts the judge-check deck sets within ~0.02 of real gae08 results (bot decks 0.504 predicted vs 0.505 real); the 17Lands model had the direction wrong.
- E3 passed (`results/e3-*.json`, ±0.013): sims 8 **0.649** (predicted +0.134, real +0.149); sims 32 **0.677** (+0.164 / +0.177). The sims-128 and heuristic arms never ran: `bridge-e3` was paused at 13:21 when it overloaded the Mac.
- E4 folded into cycle 0 (bridge-draft from 11:42); E5, E6 skipped.
- E7: draft PPO 15–22 s/iteration (Mac); play PPO 72 s/iteration (PC); a 3,200-deck label batch ~8.5 min.
- E8 passed: one dry cycle (`bridge-dry`, 11:43–12:03) ran every step; two JSON bugs fixed (9ef50a7).

## Verdict
All gates that ran passed, so the bridge run started at 12:09. E3's win was later shown to be partly the pool leak (no-leak search 0.615 vs leak 0.642, `2026-12-18-mtg-draft-search-noleak`).

## Next
`2026-12-18-mtg-bridge-run`. The 128-sim E3 arm was never measured.

## Sources
- `mtg/BRIDGE_RUN.md` ("Phase 0 results"); `mtg/data.nosync/bridge/{s0.report.json,config.json,phase0/e3*}`; `runs/bridge-e3/`, `runs/bridge-dry/`.
- `code/e2.py` from `experiments/recovered/scratch/206007633408/scratchpad/e2.py`.
- Transcript `cf083d75-…jsonl` user 11:17, 11:23 local; `4a81ad7f-…jsonl` assistant 12-18 20:46.
- Confidence: high for E1/E3/E8 (files); E2 and E7 numbers are from BRIDGE_RUN.md.
