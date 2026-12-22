---
id: 2026-12-03-wingspan-v2-core-c2c-run
title: v2-core-c2c: a 4-player core net branched from the 2-player c2c gen 14
area: wingspan
kind: run
status: stopped
started: 2026-12-03 18:01
ended: 2026-12-04 ~08:00 (during gen 27)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-v2a-run, 2026-12-03-wingspan-c2-ladder-runs, 2026-12-03-wingspan-bird-ratings-composite]
---

<!-- wingspan-backfill -->

## Question

The user wanted bird ratings for core: "I'd like them to be run on core. Do we have a workable 4-player core net? If not can we get one" (2026-12-03 17:56 local), "Yeah try branching" (18:00). The check first: does c2c (2p core) already play 4p core better than v2a?

## Setup

- Check: 4p core arena vs `mcts:200:rollout`, 100 games each (`data.nosync/arena/core4/`): c2c gen 14 and v2a gen 16, both mix 0.5.
- Run: `tools/branch_run.sh` from c2c@14 with `players=4 games=3000 sprt_p0=0.25 sprt_p1=0.29`; c2c's 2-player replay not carried over; no bench data, no panel (`runs/v2-core-c2c/BRANCH.json`, `config.json`). Commit `acda9ca` records the run.

## Decision rule

SPRT gate 0.25 vs 0.29 against the best net; anchor vs rollout. No stop rule.

## Results

Pre-check (4p core, vs rollout, 100 games):

| net | win share ± 95% | points vs rollout |
|---|---|---|
| c2c gen 14 (2p-trained) | 0.645 ± 0.077 | +7.97 ± 1.09 |
| v2a gen 16 (4p all sets) | 0.445 ± 0.087 | +3.66 ± 1.93 |

Run (gens 1–14 are c2c's own, inherited):

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 15 | 2026-12-03 19:08 | yes | 0.775 | 12.08 |  |  |
| 16 | 2026-12-03 20:05 | yes | 0.78 | 12.61 |  |  |
| 17 | 2026-12-03 21:25 | no | 0.86 | 14.07 |  |  |
| 18 | 2026-12-03 22:27 | yes | 0.87 | 13.91 |  |  |
| 19 | 2026-12-03 23:52 | no | 0.82 | 15.27 |  |  |
| 20 | 2026-12-04 01:01 | yes | 0.895 | 16.34 |  |  |
| 21 | 2026-12-04 02:06 | no | 0.86 | 16.01 |  |  |
| 22 | 2026-12-04 03:25 | no | 0.825 | 15.24 |  |  |
| 23 | 2026-12-04 04:58 | yes | 0.885 | 16.82 |  |  |
| 24 | 2026-12-04 05:53 | no | 0.89 | 15.9 |  |  |
| 25 | 2026-12-04 07:01 | yes | 0.875 | 16.46 |  |  |
| 26 | 2026-12-04 07:58 | no | 0.865 | 16.57 |  |  |

## Verdict

A 2p-core net was the better start for 4p core. The run improved vs rollout to 0.875–0.895 win share (gen 20–25), best gen 25, but had no outside 4p yardstick. Its gen-25 policy later served as the weak reference opponent for ppo4's evals.

## Next

Stopped 2026-12-04 during gen 27 (`RUNS.md`). Core bird ratings from gen 25, 10,000 games (`2026-12-03-wingspan-bird-ratings-composite`). c2c gen 25's policy seeded `2026-12-06-wingspan-birdvalue-pilot` and was ppo4's eval baseline (`2026-12-06-wingspan-ppo4-run`). Self-play replay deleted 2026-12-04.

## Sources

- `wingspan/data.nosync/runs/v2-core-c2c/`, `wingspan/data.nosync/arena/core4/*.summary.json` (certain); `wingspan/RUNS.md`.
- session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-03 17:56, 18:00 local).

