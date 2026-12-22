---
id: 2026-12-05-wingspan-value-check-c3b9
title: Value check on c3b gen 9: does our value head undervalue brown-power engines?
area: wingspan
kind: analysis
status: done
started: 2026-12-05 ~10:40
ended: 2026-12-05 11:22
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-handover-r1-ablation, 2026-12-05-wingspan-c4a-margin-target-run]
---

<!-- wingspan-backfill -->

## Question

Their net builds brown-power engines; ours does not. Is it because our value head undervalues positions with more brown birds?

## Setup

- `xarena --valuelog` (raw net value and score per decision) on the handover games; residual = real − predicted final margin, by number of brown birds per seat, within each side.

## Decision rule

Logged threshold: the residual grows with brown birds within a side.

## Results

- **`value-check-c3b9`** (logged 2026-12-05 11:22:25): hypothesis: Our value head undervalues brown-power engines. Flag/setup: `xarena --valuelog (raw net value/score per decision), handover games`. Baseline: -. Metric: real - predicted final margin, by seat brown birds within side. Result: **0.0** ± 1. Threshold: residual grows with brown birds within a side. Decision: **reject**. Note: Within their seats the margin residual is flat (+12 to +13.5 for 2-6 brown birds); within ours it shrinks slightly with more brown. The pooled brown-lead trend is a side confound. Score head is far too low for their seats (+24 to +37): it only knows self-play score levels.

## Verdict

Rejected as stated: within a side the residual is flat in brown birds. The pooled brown trend was a side confound. It found something larger: the score head predicts their seats' final scores 24–37 points too low, so it only knows self-play score levels.

## Next

With the user's question "also, running up the score is winning, no?" (2026-12-05 11:15 local), this led to comparing value targets: ours `0.7·win + 0.3·softmax(score/8)` vs their final margin → `TRAINING_LESSONS.md` "Value target: win or score? … Never blend them" → `2026-12-05-wingspan-c4a-margin-target-run`.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `value-check-c3b9`; `wingspan/RETROSPECTIVE.md` §1. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 11:15 local).

