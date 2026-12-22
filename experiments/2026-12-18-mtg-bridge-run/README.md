---
id: 2026-12-18-mtg-bridge-run
title: Bridge run - joint draft/build/play loop with a scorer refit on our own games
area: mtg
kind: run
status: done
started: 2026-12-18 12:09
ended: 2026-12-20 11:21
machine: both
asked_by: user
recorded: reconstructed (decision log, run mirrors, BRIDGE_RUN.md, BRIDGE_FINAL_REPORT.md, transcripts)
related: [2026-12-18-mtg-bridge-phase0, 2026-12-18-mtg-draft-search-noleak, 2026-12-21-mtg-bridge-final-eval, 2026-12-21-mtg-next-bridge-phase0]
---

## Question
Can one agent that drafts, builds and plays FDN improve when each layer's reward comes from the next layer's real results (play trains on the drafters' decks; the scorer S is refit each cycle on those games; draft trains against S)? User: "start a run that bridges everything… This will be a test using both computers that will aim to end roughly 8am Monday, so 68 hours" (12-18 11:17).

## Setup
- Code: `mtg/tools/bridge.py` (6e212a2 → f6666e2: sequential single-computer mode), search-profile gate arm d9cac51, SSD-write fix 50db813, `selfplay/tools/peer_pull.py`.
- Driver job `bridge` (config `results/config.json`): per cycle pull play net → play gate → 8 label batches → refit S (C 0.1, holdout every 4) → 400 draft iterations → draft gate. Gates: 8,000 play deals; ladder 500 deals.
- `bridge-play` (PC; `results/bridge-play-config.json`): PPO from `fdn-ab3-dense-gae08/state.pt`, gae 0.8, value-detach, critic-dense 64, seed 11, decks refreshed from the drafters (`bridge-pull`, every 20 min).
- `bridge-draft` (Mac, later PC; `results/bridge-draft-config.json`): PPO from `pretrain/fdn-pick`, seed 3, `MTG_DECK_MODEL` = current S.
- Pre-set gates (`mtg/BRIDGE_RUN.md`): play rolls back if worse than the previous net by its CI; play frozen after 3 plateau evals; draft candidate must be ≥ previous − CI, two rejections freeze draft; Goodhart gap > 0.05 skips draft training for the cycle, > 0.10 freezes it; scorer refit kept only if held-out gain ≥ 80% of the previous fit.
- Timeline: paused 13:38 Friday (SSD wear; Mac overloaded by E3 running alongside); resumed 21:25; later the whole loop moved to the PC; stopped itself Sunday 11:21.

## Decision rule
The gate table above, written before the run.

## Results
Full decision log: `results/decisions.jsonl`. Per cycle (±0.02 play, ±0.015 draft):

| cycle | play iter | play vs accepted | play vs bot | draft vs accepted | draft vs heur decks | pred − real | search-profile vs heur |
|---|---|---|---|---|---|---|---|
| 0 | 24 | 0.528 | 0.752 | **0.663** | 0.715 | −0.010 | 0.699 |
| 1 | 411 | 0.583 | 0.746 | 0.514 | 0.717 | +0.011 | 0.713 |
| 2 | 1,050 | 0.524 | 0.766 | 0.500 | 0.725 | +0.006 | 0.697 |
| 3 | 1,200 | 0.494 | 0.757 | 0.486 | 0.730 | +0.005 | 0.692 |
| 4 | 1,350 | 0.490 | 0.776 | 0.500 | 0.721 | +0.016 | 0.715 |
| 5 | 1,500 | 0.523 | 0.761 | 0.496 | 0.727 | +0.006 | 0.685 |
| 6 | 1,660 | 0.489 | 0.773 | 0.502 | 0.723 | +0.010 | 0.699 |
| 7 | 1,810 | 0.480 | 0.790 | 0.477 (rejected) | 0.717 | +0.020 | 0.715 |
| 8 | 1,960 | 0.495 (plateau 3: play frozen) | 0.769 | 0.459 (rejected: draft frozen) | 0.727 | −0.000 | 0.707 |

Scorer held-out gain vs coin: 0.045 → 0.046 at cycle 0, then 0.022–0.029 from cycle 1. Final nets: play `bridge-play/nets/i01960` (c08), draft `bridge-draft/nets/i03080`.

## Verdict
Worked overall but both layers stopped halfway, by their own pre-set rules, 19 hours early. Play's gain came by ~iteration 1,050; the drafter made one real step in cycle 0 and was flat after. No Goodhart: predicted − real never exceeded 0.02. The likely limit is the thin scorer signal (~2.4 points over a coin once decks improved).

## Next
`2026-12-21-mtg-bridge-final-eval`; then `mtg/NEXT_BRIDGE_IDEAS.md`: expert iteration for play (`2026-12-21-mtg-play-expert`) and the next Phase 0 tests (`2026-12-21-mtg-next-bridge-phase0`). Don't run more plain-PPO play past its plateau, or draft cycles when play hasn't moved.

## Sources
- `mtg/data.nosync/runs/bridge/{decisions.jsonl,ppo.out}`, `bridge/{config.json,state.json,cycles.jsonl}`, mirrors `runs/bridge-play`, `runs/bridge-draft`, `runs/bridge-pull`.
- `mtg/BRIDGE_RUN.md`, `mtg/BRIDGE_FINAL_REPORT.md` (tables).
- Transcripts `cf083d75-…jsonl` (12-18 11:17 request), `4a81ad7f-…jsonl` (12-18 13:15–21:28 pause/resume).
- Confidence: high.
