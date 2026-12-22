---
id: 2026-12-16-mtg-fdn-play-night1
title: First FDN play PPO run (fdn-play-night1) and its critic diagnosis
area: mtg
kind: run
status: stopped
started: 2026-12-16 23:33
ended: 2026-12-17 00:52
machine: pc
asked_by: user
recorded: reconstructed (run mirror, committed report, session transcript)
related: [2026-12-16-mtg-fdn-draft-1, 2026-12-17-mtg-critic-window-test, 2026-12-17-mtg-critic-fix-ab, 2026-12-17-mtg-critic-study]
---

## Question
Can plain PPO self-play learn FDN play from scratch overnight on the PC, on 17Lands human decks? The user asked to "calibrate the run so that it lasts 8 hours" (12-16 22:06). The follow-up analysis asked why it plateaued.

## Setup
- Code: `selfplay/train/ppo.py` (main at the time), PC release `mtg-play.exe`; Windows file-locking crash fixed later in b6d7d01. Diagnosis tool `mtg/tools/critic_diag.py` (9b63bd8).
- Run: `mtg/data.nosync/runs/fdn-play-night1` (PC; Mac holds a mirror). Config in `results/run-config.json`: 2 players, 1,000 games/iteration, 256×6 trunk, lr 3e-4, 3 epochs, minibatch 4096, ent 0.01, vcoef 1.0, pvcoef 0.5, GAE λ 0.95, past_prob 0.2, eval every 25 (100 deals), 16 threads, CUDA, seed 1, `--stop-at` 08:33.
- Decks: `mtg/data.nosync/human/fdn-decks.jsonl` (137k 17Lands decks). Reward ±1.
- Diagnosis: `python3.12 mtg/tools/critic_diag.py mtg/data.nosync/runs/fdn-play-night1 OUT.json 1000` (2 × 1,000 fresh games with i136 weights plus value-only refits).
- Baselines: heuristic bot; earlier nets of the run.

## Decision rule
none set (an 8-hour calibrated run; no stopping rule).

## Results
Crashed at iteration 136 (00:52) on a Windows file-lock bug.

| iteration | vs heuristic win | margin | vs past net |
|---|---|---|---|
| 25 | 0.550 ± 0.065 | +0.20 | 0.515 (i10) |
| 50 | 0.585 ± 0.064 | +0.34 | 0.475 (i30) |
| 75 | 0.565 ± 0.059 | +0.26 | 0.490 (i30) |
| 100 | 0.545 ± 0.056 | +0.18 | 0.475 (i30) |
| 125 | 0.575 ± 0.064 | +0.30 | 0.515 (i100) |

- critic_ev (held out, before update) below 0 at all 136 iterations: mean −0.13, best −0.007.
- Fresh-game diagnosis: critic EV −0.08, corr 0.40, mean |prediction| 1.70 of max 2; 79% of predictions in the extreme bins; a 4-number life-total regression gets EV 0.18.
- Value-only refit on batch A: 1 epoch → train EV 0.93, held-out +0.02; 3 epochs → 1.00 / −0.10. Memorisation within one update.
- Games shortened from 28 to ~16 turns by iteration 25; mulligans learned (85–93% keep 7).
- Eval files in `results/eval/`.

## Verdict
The policy learned the basics in ~25 iterations then plateaued; the critic memorised each iteration's ~1,000 game outcomes through the shared trunk and so added noise. This is the root finding behind every critic fix that followed. The 200-game evals were too coarse (±6 points) to see slow progress.

## Next
Led to `--value-window/--value-holdout/--adv-fallback` (53e62fa; `2026-12-17-mtg-critic-window-test`), `--value-detach` (a8e70bf) and `--critic-dense` (72a8203) (`2026-12-17-mtg-critic-fix-ab`, `2026-12-17-mtg-critic-study`). Do not rerun plain shared-trunk critics on MTG.

## Sources
- `reports/FDN play run 2026-12-16.md` (commit 9b63bd8; full tables).
- Mirror `mtg/data.nosync/runs/fdn-play-night1/` (config, status, log.jsonl, eval/).
- Transcript `4a81ad7f-…jsonl`: user 12-16 22:06 and 12-17 10:05 local; assistant 12-17 10:06.
- Confidence: high (logs and committed report).
