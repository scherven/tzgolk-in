---
id: 2026-12-06-wingspan-ppo4-run
title: ppo4: 4-player core PPO (512×8) as the agent for core bird values, with a ranking per 100 iterations
area: wingspan
kind: run
status: done
started: 2026-12-06 22:04
ended: 2026-12-08 02:44
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-06-wingspan-birdvalue-pilot, 2026-12-06-wingspan-birdvalue-refs, 2026-12-07-wingspan-final-4p-stats, 2026-12-03-wingspan-v2-core-c2c-run]
---

<!-- wingspan-backfill -->

## Question

Train the strongest feasible 4-player core agent for the bird ranking. The user: "Yes, start both" (2026-12-06 22:00 local), "make it as big as you think is reasonable, i want maximal accuracy over time" (22:01), "let's save snapshots or take rankings as it goes so we can see it develop" (23:25).

## Setup

- `train/ppo.py --run ppo4 --players 4 --sets core --width 512 --blocks 8 --games 500` (about ppo1's records per update), otherwise ppo1's settings, from scratch, 12 threads (`runs/ppo4/config.json`). Margin = own score − mean of others; value head softmax(score/25) over seats.
- Eval every 25 iterations: `arena`, argmax policy vs 3 seats of v2-core-c2c gen 25's policy (`eval-baseline-c2c-gen0025.safetensors`), 50 blocks (200 games).
- Every iteration's bird log kept (`runs/ppo4/birdlog/`); `bird_value.py watch` ranks each 100-iteration window (`birdrank/value/ppo4-timeline.md`).
- Stopped 2026-12-07 17:39 at i1619 and resumed with lr annealed 3e-4 → 3e-5 over i1620–2420; at i2420 `tools/final_stats.py` stopped it (i2424) and froze the net.
- Uncommitted commands recovered from the session transcript: `code/transcript_ppo4_birdvalue_cmds.sh` (ppo4 launch, ppo.py 4-player edits and bird_value.py commands).

## Decision rule

none set for strength. Ranking stability was judged by window-to-window Spearman and top-5 persistence.

## Results

- **`ppo4-anneal`** (logged 2026-12-07 17:42:22): hypothesis: —. Flag/setup: ``. Baseline: —. Metric: —. Result: **+27.0 vs 3x c2c g25 at i1325**. Threshold: none. Decision: **anneal lr 3e-4->3e-5 over i1620-2420**. Note: ppo4 gaining ~1 pt/200 iterations; top-5 birds stable since i800; after the anneal, a 400k-game bird ranking with the final net

Eval vs 3× v2-core-c2c gen 25 policy (points vs baseline, mean of 200-game evals per window):

| iterations | ppo4 |
|---|---|
| 0–200 | +6.4 (8) |
| 200–400 | +18.1 (8) |
| 400–600 | +21.6 (8) |
| 600–800 | +22.7 (8) |
| 800–1000 | +25.0 (8) |
| 1000–1200 | +26.4 (8) |
| 1200–1400 | +27.1 (8) |
| 1400–1600 | +28.5 (8) |
| 1600–1800 | +29.0 (8) |
| 1800–2000 | +30.4 (8) |
| 2000–2200 | +32.5 (8) |
| 2200–2400 | +33.3 (8) |

Ranking timeline (per 100-iteration window, ~40k games each; `results/ppo4-timeline.md`): agreement with the previous window 0.73–0.82 Spearman (top-20 overlap 18–20); top 3 (Franklin's Gull, Killdeer, Belted Kingfisher) unchanged from i200; median CI ±0.33 per window; vs ppo1-2p 0.61–0.72, vs bmb-2p 0.54–0.64.

## Verdict

Strong and stable enough: +27 vs the c2c-g25 table at i1325, ~+34 after the anneal (window 2300–2400; ~+29.5 before it). The top birds were stable from i200–800 on, long before strength plateaued. There is no outside 4p yardstick: strength is relative to a weak baseline only.

## Next

The frozen i2420 net produced the final 400k-game ranking and the game statistics (`2026-12-07-wingspan-final-4p-stats`).

## Sources

- `wingspan/data.nosync/runs/ppo4/{config.json,log.jsonl,eval/}`, `runs/ppo4.out`, `birdrank/value/ppo4-timeline.md` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`ppo4-anneal`).
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-06 22:00–23:25 local); memory `training-campaign.md`; `wingspan/RUNS.md`.

