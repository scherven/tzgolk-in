---
id: 2026-12-01-wingspan-tier1-loo-reference
title: Tier 1 leave-one-out of the keepers, and the Tier-1 reference net
area: wingspan
kind: test
status: done
started: 2026-12-01 ~19:25
ended: 2026-12-01 19:55
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-tier1-f1-dropout-rescale, 2026-12-01-wingspan-tier1-i3-small-net]
---

<!-- wingspan-backfill -->

## Question

Does each kept change still help on top of the others? Removing it should raise test value CE. The stack also produced the reference net that every Tier-2 and night arena used.

## Setup

- `tools/queue_tier1.py` leave-one-out stage (`e5832d3`); full stack `--drop-mode rescale --width 128 --blocks 3`; paired seeds 1–3, 3,000 steps on `d_roll_v1`. Commit `ad0a8ea`.
- Reference: `data.nosync/experiments/tier1/reference/ref.safetensors`, exported from the I3 w128b3 seed-1 net, parity checked.

## Decision rule

Removing a keeper raises value CE by more than δ = 0.005 on all seeds, without a panel regression.

## Results

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `LOO:full` | `--drop-mode rescale --width 128 --blocks 3` | test value_ce | 1.0955 ± 0.0046 | 1.0975, 1.0938, 1.0951 | 0.658 | value_ce:0.005 | baseline |
| `LOO:minus_F1-dropout` | `--width 128 --blocks 3` | test value_ce (arm - baseline) | 0.0391 ± 0.0053 | 0.0368, 0.0395, 0.041 | 0.652 | value_ce:0.005 | keep |
| `LOO:minus_I3-small-net` | `--drop-mode rescale` | test value_ce (arm - baseline) | 0.0131 ± 0.0078 | 0.0167, 0.0119, 0.0107 | 0.614 | value_ce:0.005 | panel-regressed |

- **`T1-reference`** (logged 2026-12-01 19:55:07): hypothesis: —. Flag/setup: `--drop-mode rescale --width 128 --blocks 3`. Baseline: —. Metric: —. Result: **None**. Threshold: none. Decision: **reference net**. Note: <ref> (from data/experiments/tier1/I3-small-net/w128b3/s1/final.pt); parity ok

Full table: `results/LOO.summary.md`.

## Verdict

Both keepers still matter: removing rescale costs +0.039 value CE, removing the small net +0.013 (all seeds). The `minus_I3-small-net` arm was labelled `panel-regressed`: without the small net, the raw-policy panel also fell (0.614 ± 0.029 vs the full stack's 0.658 ± 0.026; `results/LOO.summary.md`). So I3 helps on both measures; the label describes the arm, not the keeper.

## Next

The reference net is the candidate in `2026-12-01-wingspan-leaf-mix`, `2026-12-01-wingspan-search-options`, `2026-12-02-wingspan-n4-search-knobs` and N3.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `LOO:*`, `T1-reference`. Certain.

