---
id: 2026-12-01-wingspan-tier1-f1-dropout-rescale
title: Tier 1 F1: rescale card-dropout survivors (train/inference mismatch)
area: wingspan
kind: test
status: done
started: 2026-12-01 ~14:30
ended: 2026-12-02 02:59
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-all4-run, 2026-12-01-wingspan-frozen-bench-data, 2026-12-01-wingspan-tier1-loo-reference]
---

<!-- wingspan-backfill -->

## Question

all4's trainer masked 50% of card rows with no 1/(1−p) rescale, so at inference the net saw ~2× the card signal. Does rescaling (or random-rate dropout) lower test value cross-entropy, and does the net then play better under search? Top item of `IMPROVEMENT-PLAN.md`.

## Setup

- Code: `train/train.py --drop-mode {old,rescale,random}`, `tools/ab_train.py` (`8e87bf7`, `995947c`), queued by `tools/queue_tier1.py` (`09d21d3`/`e5832d3`); search checks `tools/queue_tier2.py` (`decc0c7`). Logged commits `ad0a8ea`; `f4aae22`.
- Data: `d_roll_v1` train, test on `d_roll_v1/test` (2,000 games). 3,000 steps, paired seeds 1/2/3 (same init and batch order across arms).
- Search check: `mcts:200:NET,mix=0.5` (and mix 0.25 "value side") vs the same with the baseline net, 200 blocks, 4p all sets.

## Decision rule

Tier 1 (pre-registered): keep if all 3 paired differences share a sign, the mean beats δ = −0.01 nats of value CE, and panel (b) (raw policy vs random) does not regress. A Tier-1 keeper must also win a Tier-2 arena with its net (utility > 0.25 by its CI, then the seed-1047 confirmation).

## Results

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `F1-dropout:base` | — | test value_ce | 1.1426 ± 0.008 | 1.1463, 1.1405, 1.1409 | 0.63 | value_ce:-0.01 | baseline |
| `F1-dropout:rescale` | `--drop-mode rescale` | test value_ce (arm - baseline) | -0.034 ± 0.0041 | -0.0321, -0.0348, -0.0351 | 0.614 | value_ce:-0.01 | keep |
| `F1-dropout:random` | `--drop-mode random` | test value_ce (arm - baseline) | -0.0094 ± 0.0067 | -0.0125, -0.0074, -0.0084 | 0.666 | value_ce:-0.01 | no-gain |

References: uniform 1.386; score-only logistic value CE 1.1815. Rescaling also lowered value CE on the low-overlap test subset (−0.037 ± 0.014). Full table: `results/F1-dropout.summary.md`.

Search checks:

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `T1-F1-dropout-search-rescale` | `mcts:200:<F1-dropout:rescale>,mix=0.5` | `mcts:200:<F1-dropout:base>,mix=0.5` | 0.302 ± 0.027 | 0.31 ± 0.031 | 0.68 ± 1.04 | 200 (800) | keep |
| `T2-valueside-mix0.25-F1-dropout-rescale` | `mcts:200:<F1-dropout:rescale>,mix=0.25` | `mcts:200:<F1-dropout:base>,mix=0.25` | 0.3 ± 0.027 | 0.305 ± 0.031 | 0.69 ± 1.11 | 200 (800) | keep |
| `T2-valueside-mix0.25-F1-dropout-rescale-confirm1047` | `mcts:200:<F1-dropout:rescale>,mix=0.25` | `mcts:200:<F1-dropout:base>,mix=0.25` | 0.314 ± 0.027 | 0.322 ± 0.031 | 1.79 ± 1.08 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |

## Verdict

Keep. Rescale lowered test value CE by 0.034 on all three seeds and won every search arena (utility 0.30–0.31 vs 0.25 even). Random-rate dropout did not reach δ. Rescale's raw-policy panel was slightly lower than base (0.614 ± 0.029 vs 0.630 ± 0.029, inside the CI), so it passed the no-regression check. The base arm's value CE (1.143) was barely below the score-only model (1.18): the value head knew little beyond the current score.

## Next

`drop_mode rescale` became the default for every later run. Leave-one-out in `2026-12-01-wingspan-tier1-loo-reference`.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `F1-dropout:*`, `T1-F1-dropout-search-rescale`, `T2-valueside-mix0.25-F1-*`. Certain.
- `wingspan/data.nosync/experiments/tier1/F1-dropout/summary.md`; `wingspan/IMPROVEMENT-PLAN.md`.

