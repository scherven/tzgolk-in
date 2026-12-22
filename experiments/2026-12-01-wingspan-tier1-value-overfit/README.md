---
id: 2026-12-01-wingspan-tier1-value-overfit
title: Tier 1 V1: early stopping and per-game value weighting against value-head memorisation
area: wingspan
kind: test
status: done
started: 2026-12-01 ~16:10
ended: 2026-12-01 18:19
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-11-30-wingspan-proof-run, 2026-12-01-wingspan-tier1-f1-dropout-rescale]
---

<!-- wingspan-backfill -->

## Question

The value head memorised games: ~300 correlated records share one outcome. Does early stopping without the 25% floor, or per head, keep a less memorised net (V1c)? Does weighting the value loss per game, or using only K=16 positions per game, help (V1a)? Plan item V1, stacked on the F1 keeper.

## Setup

- Code: `train/train.py` flags `--early-floor`, `--early-metric`, `--value-per-game`, `--value-positions` (`8e87bf7`), `tools/ab_train.py`, `tools/queue_tier1.py`. Logged commits `ad0a8ea`.
- Same frozen data, steps and paired seeds as F1, on top of `--drop-mode rescale`.

## Decision rule

Same Tier-1 rule as F1: all 3 seeds same sign, mean beyond δ (−0.01 value CE), panel not regressed.

## Results

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `V1c-early-stop:base` | `--drop-mode rescale` | test value_ce | 1.1086 ± 0.0121 | 1.1142, 1.1057, 1.1058 | 0.614 | value_ce:-0.01 | baseline |
| `V1c-early-stop:nofloor` | `--drop-mode rescale --early-floor 0` | test value_ce (arm - baseline) | 0 ± 0 | 0, 0, 0 | 0.614 | value_ce:-0.01 | mixed-sign |
| `V1c-early-stop:perhead` | `--drop-mode rescale --early-floor 0 --early-metric per-head` | test value_ce (arm - baseline) | 0.0003 ± 0.0129 | -0.0047, 0.0057, 0 | 0.782 | value_ce:-0.01 | mixed-sign |
| `V1a-value-per-game:base` | `--drop-mode rescale` | test value_ce | 1.1086 ± 0.0121 | 1.1142, 1.1057, 1.1058 | 0.614 | value_ce:-0.01 | baseline |
| `V1a-value-per-game:pergame` | `--drop-mode rescale --value-per-game 1` | test value_ce (arm - baseline) | 0.0006 ± 0.0022 | 0.0001, 0.0017, 0.0001 | 0.593 | value_ce:-0.01 | mixed-sign |
| `V1a-value-per-game:k16` | `--drop-mode rescale --value-positions 16` | test value_ce (arm - baseline) | 0.0268 ± 0.016 | 0.0199, 0.0327, 0.0278 | 0.711 | value_ce:-0.01 | mixed-sign |

Full tables: `results/V1c-early-stop.summary.md`, `results/V1a-value-per-game.summary.md`.

## Verdict

Rejected: no arm passed (mixed-sign or zero). Neither early stopping nor per-game weighting moved test value CE on the frozen data.

## Next

Not adopted. Per-game weighting was tried again on c4a data in `2026-12-05-wingspan-value-fit-c4a`, again with no effect. Don't retry without a new reason: two data sets agree.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `V1c-early-stop:*`, `V1a-value-per-game:*`. Certain.
- `wingspan/data.nosync/experiments/tier1/{V1c-early-stop,V1a-value-per-game}/summary.md`.

