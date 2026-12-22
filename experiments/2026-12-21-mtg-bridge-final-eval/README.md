---
id: 2026-12-21-mtg-bridge-final-eval
title: Bridge run final evaluation - ladder, real pods, phase and search
area: mtg
kind: arena
status: done
started: 2026-12-21 08:43
ended: 2026-12-21 09:59
machine: mac
asked_by: user
recorded: reconstructed (job folder, results, committed report)
related: [2026-12-18-mtg-bridge-run, 2026-12-21-mtg-play-expert, 2026-12-21-mtg-next-bridge-phase0, 2026-12-20-mtg-timing-rules-ab]
---

## Question
What did the bridge run buy, layer by layer, and what should the next run be? Phase 2 of the approved plan in `mtg/BRIDGE_RUN.md`. It ran on the Mac from its mirror of the PC's runs because the PC's trainctl server stopped answering.

## Setup
- Code: `mtg/tools/bridge_final.py` (494a319), one resumable trainctl job `bridge-final` (`results/run-config.json`), binaries `heur-lab/bin/mtg8` and `mtg-play7`, 8 threads, nice 15. A smoke pass is in `results/smoke-summary.md`.
- Pieces (17): ladder of start/c00–c07 vs the final play net c08 (400 paired deals); c08 vs bot (arena); c08 vs `phase:hard` and `phase:hard:noeffect` (rooms, heuristic drafts); 32-sim CRN search over c08 vs c08 (100 deals); four pods (one agent seat vs seven heuristic seats, 1,000 rooms each).
- Decks in arenas: the final drafter's (`runs/bridge/decks/current.jsonl`).

## Decision rule
From BRIDGE_RUN.md: "the best drafter (net or search-profile, never leak) in a real pod with the final play net". From BRIDGE_FINAL_REPORT: distil draft search only if it beats the trained drafter.

## Results
(`results/summary.md`, `results/summary.json`)

| test | win |
|---|---|
| ladder: start / c00 / c01 / c02 / c03–c07 vs c08 | 0.388 / 0.383 / 0.466 / 0.486 / 0.484–0.506 (±0.025) |
| c08 vs heuristic bot | 0.779 ±0.025 |
| c08 vs phase:hard | 0.566 ±0.020 (2,388) |
| c08 vs phase:hard:noeffect | 0.560 ±0.020 (2,397) |
| search 32 sims over c08 vs c08 | 0.580 ±0.050, margin +0.32 (200 games) |
| pod: final drafter + c08 | **0.892 ±0.011** |
| pod: heuristic draft + c08 | 0.758 ±0.015 |
| pod: pretrained pick + gae08 | 0.670 ±0.017 |
| pod: heuristic draft + gae08 | 0.666 ±0.017 |

## Verdict
Play is worth +9 points in pods (0.666 → 0.758) and the trained drafter +13 (0.758 → 0.892); the pretrained pick net equals the heuristic drafter. Play gains stopped by cycle 2. Search over c08 is the one lever with a large measured gain (+8), but that number rests on 200 games (±0.05). Not done: the per-card GIH WR / ALSA table.

## Next
`play-expert` (expert iteration toward 32-sim search; `2026-12-21-mtg-play-expert`) and the Phase 0 tests in `mtg/NEXT_BRIDGE_IDEAS.md` (`2026-12-21-mtg-next-bridge-phase0`). The 0.580 search number is being re-examined (sims-64 gave exactly the same result).

## Sources
- `mtg/data.nosync/bridge/final/` (summary.md, summary.json, search.json, per-piece logs), `runs/bridge-final/`.
- `mtg/BRIDGE_FINAL_REPORT.md`.
- Confidence: high.
