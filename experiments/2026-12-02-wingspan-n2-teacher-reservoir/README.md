---
id: 2026-12-02-wingspan-n2-teacher-reservoir
title: Night N2: train on greedy3-playout teacher games instead of (or with) random-playout games
area: wingspan
kind: test
status: done
started: 2026-12-02 ~12:10
ended: 2026-12-02 16:33
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-frozen-bench-data, 2026-12-01-wingspan-i4-greedy3-playouts]
---

<!-- wingspan-backfill -->

## Question

greedy3-playout search is a stronger player than random-playout search. Do nets trained on its games (d_g3_v1) play better? This decides the bootstrap teacher and reservoir for the first run.

## Setup

- Data: `d_roll_v1` (random-playout rollout games) vs `d_g3_v1` (greedy3 playouts), 10k games each or both; `queue_night.py`. Value CE is a diagnostic only (the test set is random-playout games); the arenas decide.
- Arenas: each net with `mcts:200,mix=0.5` vs the base net, 200 blocks, 4p all sets. Logged commits `98c2bf8`; `b9395ab`.

## Decision rule

Arena: utility > 0.25 by CI (the arenas decide; loss alone never decides).

## Results

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `N2-teacher:base` | — | test value_ce | 1.0958 ± 0.004 | 1.0977, 1.0948, 1.095 |  | value_ce:-0.01 | baseline |
| `N2-teacher:roll10k` | `--window-games 10000` | test value_ce (arm - baseline) | 0.0409 ± 0.0051 | 0.0396, 0.0399, 0.0433 |  | value_ce:-0.01 | mixed-sign |
| `N2-teacher:g3_10k` | `--replay data.nosync/bench/d_g3_v1/train` | test value_ce (arm - baseline) | 0.0454 ± 0.0051 | 0.0431, 0.046, 0.0471 |  | value_ce:-0.01 | mixed-sign |
| `N2-teacher:both` | `--replay data.nosync/bench/d_g3_v1/train data.nosync/bench/d_roll_v1/train --window-games 40000` | test value_ce (arm - baseline) | -0.0115 ± 0.0053 | -0.0133, -0.0091, -0.012 |  | value_ce:-0.01 | keep |

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `N2-teacher-g3_10k` | `mcts:200:data.nosync/experiments/night/N2-teacher/g3_10k/s1/net.safetensors,mix=0.5` | `mcts:200:data.nosync/experiments/night/N2-teacher/base/s1/net.safetensors,mix=0.5` | 0.189 ± 0.022 | 0.184 ± 0.026 | -4.1 ± 1.13 | 200 (800) | drop |
| `N2-teacher-both` | `mcts:200:data.nosync/experiments/night/N2-teacher/both/s1/net.safetensors,mix=0.5` | `mcts:200:data.nosync/experiments/night/N2-teacher/base/s1/net.safetensors,mix=0.5` | 0.234 ± 0.024 | 0.234 ± 0.029 | -1.33 ± 1.05 | 200 (800) | inconclusive |

Full table: `results/N2-teacher.summary.md`.

## Verdict

Drop. The g3-only net lost (0.189) and "both" was inconclusive (0.234). The teacher stayed rollout MCTS with random playouts; v2a's reservoir was `d_roll_v1/train`.

## Next

None. Note: the retrospective later traced the "rut" to the random-rollout bootstrap, so the bootstrap teacher mattered, just not in this direction (`2026-12-04-wingspan-rut-origin`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `N2-teacher:*`, `N2-teacher-*`. Certain.

