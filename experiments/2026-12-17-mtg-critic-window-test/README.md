---
id: 2026-12-17-mtg-critic-window-test
title: Critic window, holdout and fallback flags, 30-iteration Mac test
area: mtg
kind: test
status: done
started: 2026-12-17 10:11
ended: 2026-12-17 10:33
machine: mac
asked_by: user
recorded: reconstructed (run folders and session transcript)
related: [2026-12-16-mtg-fdn-play-night1, 2026-12-17-mtg-critic-fix-ab]
---

## Question
Do the night1 report's critic fixes (train the critic on a window of recent iterations, hold out games to measure it, fall back to plain returns while it is bad, lower value weights) stop the critic memorising? The user: "look at the takeaways and see if any of them are worth implementing" (10:05), "Implement them" (10:08).

## Setup
- Code: commit 53e62fa (`ppo.py --value-window N --value-holdout F --adv-fallback T`, dashboard "Critic" charts).
- Smoke: `runs/tmp-critic-test` (300 games × 6 iterations, window 3; config `results/tmp-critic-test-config.json`).
- Test: `runs/critic-window-test`: 1,000 games × 30 iterations, window 20, holdout 0.1, fallback 0, vcoef 0.25, pvcoef 0.25, 14 threads, MPS, seed 1, no evals. Config `results/run-config.json`, per-iteration log `results/log.jsonl`.
- Compared against `fdn-play-night1` iterations 11–30.

## Decision rule
Stated at launch: "If the fix works, the gap between critic_ev_fit and critic_ev_hold should close as the window fills, and critic_ev should go above 0."

## Results

| | night1 (no fixes) | this test |
|---|---|---|
| critic_ev on new games, iterations 11–30 | −0.12 to −0.23 | about 0 (−0.05 to +0.07) |
| fit EV (games trained on) | not measured | 0.96 at start, ~0.35 by iteration 20 |
| held-out EV after update | not measured | ~+0.03 mean |
| entropy at iteration 30 | 0.54 | 0.83 |
| update time | ~2 s | 5–8 s |

Fallback active on 16 of the last 20 iterations.

## Verdict
Partial: the window cut memorisation (0.96 → 0.35) so the critic no longer hurt, but it still was not useful (held-out ~0.03, below the life-total baseline's 0.18). The pre-set criterion (fit/hold gap closes, critic_ev > 0) was not met.

## Next
The PC's 60-iteration A/B with evals (`2026-12-17-mtg-critic-fix-ab`) and the offline critic study (`2026-12-17-mtg-critic-study`), which found the shared trunk and card ids to be the cause.

## Sources
- `mtg/data.nosync/runs/critic-window-test/`, `runs/tmp-critic-test/`.
- Transcript `4a81ad7f-…jsonl`: user 10:05, 10:08; assistant 10:13 (launch, criterion) and 10:34 (result) local.
- Confidence: high.
