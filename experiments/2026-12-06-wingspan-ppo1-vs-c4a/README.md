---
id: 2026-12-06-wingspan-ppo1-vs-c4a
title: ppo1 i750 raw policy vs c4a gen 7 (raw policy and 200-sim search)
area: wingspan
kind: arena
status: done
started: 2026-12-06 ~01:00
ended: 2026-12-06 02:11
machine: mac
asked_by: agent
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-ppo1-baseline, 2026-12-05-wingspan-c4a-margin-target-run]
---

<!-- wingspan-backfill -->

## Question

Head-to-head without the outside net: is ppo1's raw policy really stronger than our best MCTS agent? (Part of "make sure we get as much out of tonight as possible", 2026-12-05 23:13 local.)

## Setup

- `data.nosync/experiments/ppo1-vs-c4a/run.sh` (copied to `code/`): `arena`, 2p core, 200 blocks, `--beta 1 --temp 25`; ppo1 i750 `policy:` vs c4a gen 7 `policy:` and vs c4a gen 7 `mcts:200` (mix 0.5, greedy3, xp 0.3).

## Decision rule

none set (measurement).

## Results

- **`ppo1-vs-c4a`** (logged 2026-12-06 02:11:05): hypothesis: ppo1's raw policy is stronger than our best MCTS agent. Flag/setup: `arena 200 blocks, 2p core, ppo1 i750 policy vs c4a gen7`. Baseline: c4a gen7 raw policy; c4a gen7 mcts:200. Metric: points vs baseline (2x centred score). Result: **vs gen7 policy +15.9 (win 0.915); vs gen7 200-sim search +6.3 (win 0.656)** ± 1.24. Threshold: none. Decision: **measured**. Note: PPO policy without search beats our best search agent

## Verdict

PPO without search beats our best search agent: +15.9 points vs c4a's raw policy (win 0.915) and +6.3 vs its 200-sim search (win 0.656). This agrees with the xarena numbers, without the outside net.

## Next

Supported making ppo1 the main line.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `ppo1-vs-c4a`; `wingspan/data.nosync/experiments/ppo1-vs-c4a/`. Certain.

