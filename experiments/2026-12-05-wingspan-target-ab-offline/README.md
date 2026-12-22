---
id: 2026-12-05-wingspan-target-ab-offline
title: Offline target A/B: margin-target net vs blended-target net on the same games
area: wingspan
kind: test
status: done
started: 2026-12-05 14:21
ended: 2026-12-05 16:02
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-c4a-margin-target-run, 2026-12-05-wingspan-teacher-free-checks]
---

<!-- wingspan-backfill -->

## Question

With nothing else changed (same games, seed, steps, net), does a net trained on sigmoid(margin/25) play better than one trained on the blend? This is the retrospective's "offline target A/B (1 hour)", run as part of the user's request to "diagnose what we did wrong … how can we generalize these ideas" (2026-12-05 13:05 local).

## Setup

- `tools/target_ab.sh` (commit `ee9310b` on branch `framework-diagnostics`, not merged to main): two nets from scratch on c4a replay g0000–g0001, 12,000 steps, w256b6, seed 1, differing only in `--beta/--temp` (blend 0.3/8 vs margin 1/25); then a 2p core arena where each side searches with its own utility (agent spec `beta=/temp=`), 200 blocks, 200 sims, seed 31.
- Command: `THREADS=2 tools/target_ab.sh data/experiments/target-ab-c4a data/runs/c4a/replay/g0001 data/runs/c4a/replay/g0000` (run in the worktree `~/wingspan-diag`).

## Decision rule

Logged threshold: points vs baseline > 0 by more than the CI.

## Results

- **`target-ab-c4a`** (logged 2026-12-05 16:02:35): hypothesis: On the same games, a net trained on sigmoid(margin/25) plays better than one trained on 0.7 win + 0.3 softmax(score/8). Flag/setup: `train.py --beta 1 --temp 25 vs --beta 0.3 --temp 8; agent beta=/temp= per side`. Baseline: blend net (same data c4a g0000-g0001, seed 1, 12000 steps from scratch, w256b6). Metric: points vs baseline, 2p core arena, 200 blocks, 200 sims. Result: **4.045** ± 1.07. Threshold: > 0 by more than CI. Decision: **accept: margin target better**. Note: win share 0.559+-0.045. Caveat: games were made by c4a (margin-target search), which may favour the margin arm. Teacher-free: no outside net used. tools/target_ab.sh, data/experiments/target-ab-c4a

Arena summary: `results/arena.summary.json`.

## Verdict

Accept: the margin-target net beat the blended net by +4.0 ± 1.1 points (win share 0.559 ± 0.045), with no outside net involved. Caveat (logged): the games were made by c4a's margin-target search, which may favour the margin arm.

## Next

Supports keeping the margin reward (used by every PPO run). `TRAINING_LESSONS.md` lists this check as one that would have caught the problem on day 0.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `target-ab-c4a`; `wingspan/data.nosync/experiments/target-ab-c4a/`. Certain.
- Session transcript `4a21dd1f-fb19-4f5e-a6bc-a5128ae003cd.jsonl` (2026-12-05: script creation, run command, commit `ee9310b`).

