---
id: 2026-12-01-wingspan-tier1-i3-small-net
title: Tier 1 I3: a smaller net (width 128, 3 blocks) memorises less and plays at least as well
area: wingspan
kind: test
status: done
started: 2026-12-01 ~18:20
ended: 2026-12-02 07:58
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-tier1-f1-dropout-rescale, 2026-12-01-wingspan-tier1-loo-reference, 2026-12-03-wingspan-c2-offline-size-valueq]
---

<!-- wingspan-backfill -->

## Question

Does a smaller net (w128 b3 instead of w256 b6) memorise less without losing test value CE, and is it at least as strong under search, at equal sims and at equal time (it is cheaper per evaluation)?

## Setup

- Code: `train/train.py --width 128 --blocks 3`, `tools/ab_train.py`, `queue_tier1.py`, `queue_tier2.py`. Logged commits `ad0a8ea`; `f4aae22`.
- Tier 1 on `d_roll_v1` (paired seeds 1–3, on top of rescale). Arenas: 200 blocks, 4p all sets; equal time = 244 sims for the small net vs 200; seed 43 then confirmation on 1047.

## Decision rule

Tier-1 rule as F1; Tier-2: utility > 0.25 by CI, confirmed on seed 1047.

## Results

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `I3-small-net:base` | `--drop-mode rescale` | test value_ce | 1.1086 ± 0.0121 | 1.1142, 1.1057, 1.1058 | 0.614 | value_ce:-0.005 | baseline |
| `I3-small-net:w128b3` | `--drop-mode rescale --width 128 --blocks 3` | test value_ce (arm - baseline) | -0.0131 ± 0.0078 | -0.0167, -0.0119, -0.0107 | 0.658 | value_ce:-0.005 | keep |

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `T1-I3-small-net-search-w128b3` | `mcts:200:<I3-small-net:w128b3>,mix=0.5` | `mcts:200:<I3-small-net:base>,mix=0.5` | 0.31 ± 0.026 | 0.311 ± 0.031 | 3.94 ± 0.94 | 200 (800) | keep |
| `T2-I3-w128b3-eqsims` | `mcts:200:<I3-small-net:w128b3>,mix=0.5` | `mcts:200:<I3-small-net:base>,mix=0.5` | 0.319 ± 0.025 | 0.323 ± 0.029 | 3.8 ± 0.92 | 200 (800) | keep |
| `T2-I3-w128b3-eqsims-confirm1047` | `mcts:200:<I3-small-net:w128b3>,mix=0.5` | `mcts:200:<I3-small-net:base>,mix=0.5` | 0.335 ± 0.025 | 0.343 ± 0.029 | 4.07 ± 0.99 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `T2-I3-w128b3-eqtime` | `mcts:244:<I3-small-net:w128b3>,mix=0.5` | `mcts:200:<I3-small-net:base>,mix=0.5` | 0.385 ± 0.03 | 0.395 ± 0.035 | 6.59 ± 1.04 | 200 (800) | keep |
| `T2-I3-w128b3-eqtime-confirm1047` | `mcts:244:<I3-small-net:w128b3>,mix=0.5` | `mcts:200:<I3-small-net:base>,mix=0.5` | 0.363 ± 0.027 | 0.367 ± 0.032 | 6.16 ± 0.99 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `T2-valueside-mix0.25-I3-small-net-w128b3-eqsims` | `mcts:200:<I3-small-net:w128b3>,mix=0.25` | `mcts:200:<I3-small-net:base>,mix=0.25` | 0.327 ± 0.029 | 0.334 ± 0.033 | 2.99 ± 1.2 | 200 (800) | keep |
| `T2-valueside-mix0.25-I3-small-net-w128b3-eqsims-confirm1047` | `mcts:200:<I3-small-net:w128b3>,mix=0.25` | `mcts:200:<I3-small-net:base>,mix=0.25` | 0.336 ± 0.028 | 0.342 ± 0.032 | 4.09 ± 1.17 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `T2-valueside-mix0.25-I3-small-net-w128b3-eqtime` | `mcts:239:<I3-small-net:w128b3>,mix=0.25` | `mcts:200:<I3-small-net:base>,mix=0.25` | 0.325 ± 0.025 | 0.329 ± 0.029 | 3.88 ± 1.17 | 200 (800) | keep |
| `T2-valueside-mix0.25-I3-small-net-w128b3-eqtime-confirm1047` | `mcts:239:<I3-small-net:w128b3>,mix=0.25` | `mcts:200:<I3-small-net:base>,mix=0.25` | 0.353 ± 0.029 | 0.362 ± 0.034 | 4.71 ± 1.18 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |

Full Tier-1 table: `results/I3-small-net.summary.md`.

## Verdict

Keep. Value CE −0.013 (all seeds), and every arena kept on both seeds (utility 0.31–0.38 vs 0.25), equal time included. `width=128 blocks=3` became v2a's net. Hindsight: for 2p core, a bigger net was later adopted when paired with `value_q` (`2026-12-03-wingspan-c2-offline-size-valueq`). Size alone never helped there either.

## Next

v2a used w128b3. The night N1 test checked w64b2/w96b2/w192b3 (`2026-12-02-wingspan-n1-training-knobs`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `I3-small-net:*`, `T1-I3-*`, `T2-I3-*`, `T2-valueside-*I3*`. Certain.

