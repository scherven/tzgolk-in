---
id: 2026-12-01-wingspan-frozen-bench-data
title: Frozen benchmark data d_roll_v1 and d_g3_v1 (attribution-first plan)
area: wingspan
kind: run
status: done
started: 2026-12-01 ~09:40
ended: 2026-12-02 15:49
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-all4-run, 2026-12-01-wingspan-tier1-f1-dropout-rescale, 2026-12-02-wingspan-n2-teacher-reservoir]
---

<!-- wingspan-backfill -->

## Question

The user required that "we can tell what gave which improvement" (2026-12-01 08:39). The plan's answer was a fixed data set: every training change gets trained and tested on the same frozen games, with seeds paired across arms, before any loop run. A second set of games from the greedy3-playout teacher fed the N2 teacher test.

## Setup

- Code: `tools/make_bench.sh` (`733a790`), `selfplay` binary at commit `6d314df` (d_roll_v1) and `b9395ab` (d_g3_v1).
- `d_roll_v1`: `mcts:200:rollout`, 4p, all sets, full_prob 0.25, 20,000 train games (seed 101) + 2,000 test games (seed 202).
- `d_g3_v1`: `mcts:200:rollout,greedy3=0`, same settings, 10,000 train games, no test split.
- Plan and statistics: `wingspan/IMPROVEMENT-PLAN.md` §2 (frozen data, panel, noise and power table, pre-registered thresholds, explog).

## Decision rule

none (data generation). The plan set the rules the data would be used under (Tier 1: 3 paired seeds, same sign, mean beyond a pre-stated δ, panel not regressed).

## Results

| set | games | records | rate | wall | size | finished |
|---|---|---|---|---|---|---|
| d_roll_v1 | 20,000 + 2,000 test | 3,173,266 (train) | 4,575 games/h | 15,737 s | 13 GB | 2026-12-01 14:02 |
| d_g3_v1 | 10,000 | 1,568,561 | 2,879 games/h | 12,506 s | 5.8 GB | 2026-12-02 15:49 |

Manifests (`manifest.json`) record the agent, seeds, commit and selfplay binary sha256. Data stays in `wingspan/data.nosync/bench/`.

## Verdict

Done; these sets were the yardstick for Tier 1 and the night N1/N2/N5 tests, and `d_roll_v1/train` was v2a's reservoir. In hindsight (`wingspan/RETROSPECTIVE.md`), everything measured on them was about beating a weak opponent (rollout MCTS), in the hardest configuration (4p, all sets).

## Next

The per-set benches planned for v2-ceo / v2-core (`d_roll_ceo_v1`, `d_roll_core_v1`, `RUNS.md`) were never made.

## Sources

- `wingspan/data.nosync/bench/{d_roll_v1,d_g3_v1}/manifest.json` and `make.log` tails (certain).
- `wingspan/IMPROVEMENT-PLAN.md`, `wingspan/RUNBOOK.md`; session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-01 08:39 quote).

