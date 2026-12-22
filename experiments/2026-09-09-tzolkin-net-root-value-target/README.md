---
id: 2026-09-09-tzolkin-net-root-value-target
title: Train the value head on root_value (the 8,192-sim search's backed-up value) instead of z_rel — srv vs sfull
area: tzolkin
kind: test
status: done
started: 2026-09-09 22:08
ended: 2026-09-09 23:06
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N58, N58a, N62(b), N65; transcript c022ad4d subagent a50a9de5; see Sources)
related: [2026-09-09-tzolkin-net-full-buffer-retrain]
---

## Question
The session-3 brief asked for "the one measurement that would most change the picture". The value head is the weak part (bare net 0.2796 vs heuristic 0.2702 on unseen data, so the agent leans on a 50/50 heuristic blend). Every record carries `root_value`, the search's own backed-up value, which predicts the outcome better than anything (rmse 0.2485). If a head trained on it beats `eval::heuristic` alone, the blend can go to @0.0.

## Setup
- Measurement of the column (`code/root_value_stats.sh`, 200,000 records of `replay7`).
- Code: `features.batch_arrays(value_mix=λ)` sets the `rel` target to `(1-λ)·z_rel + λ·root_value`; `train.py --value-mix` (default 0.0 reproduces all prior checkpoints); committed `e913eb8`. Checked on 512 records: mix 0 == z_rel, mix 1 == root_value, midpoint exact, inputs unchanged.
- `chain2.sh` (verbatim in `code/chain2.sh`): `sfull` = SMALL, 1,578,845 records, 4,500 steps, `--value-mix 0.0`; `srv` = identical with `--value-mix 1.0`; same seeds. Then `valprobe` on `gen0020-007`.

## Decision rule
N58a: if the `--value-mix 1.0` head beats `eval::heuristic` alone, drop the blend toward @0.0.

## Results
root_value over 200k records: finite, 0% all-zero rows, centred, sd 0.2939 (z_rel 0.3605), corr with z_rel 0.7297, **rmse vs z_rel 0.2485**.

On `gen0020-007` (N65):

| | bare rmse | r | top1 | sd | slope | @0.5 rmse |
|---|---|---|---|---|---|---|
| sfull (mix 0.0) | **0.2915** | +0.5969 | 0.526 | 0.252 | 0.85 | **0.2649** |
| srv (mix 1.0) | 0.3006 | +0.5654 | 0.515 | 0.248 | 0.82 | 0.2697 |
| eval::heuristic | 0.2702 | +0.6774 | 0.585 | 0.296 | 0.82 | — |
| root_value itself | 0.2509 | +0.7229 | 0.624 | 0.292 | 0.89 | — |

Policy barely moved: CE 0.8507 vs 0.8535, top-1 0.675 vs 0.672.

## Verdict
**Refuted.** Training on root_value makes the value head worse (+0.009 bare, +0.005 blended, worse on every column). root_value's accuracy is search output from that exact node, not a function of the position; a net that sees only the position inherits the search's shrinkage and errors without its lookahead. The near-zero change in the policy heads also contradicts N35's "value-head squeeze" story — the heads are more decoupled than assumed.

## Next
`--value-mix` stays in `train.py` at default 0.0; partial mixes are a measured dead end, not an untried idea. Don't re-propose "train toward root_value" without a new reason (e.g. a different architecture that sees search statistics).

## Sources
- `rs/docs/FINDINGS-net.md` N58, N58a, N62, N65 (commit `e913eb8`).
- `c022ad4d-…/subagents/agent-a50a9de5bbb658e7e.jsonl` (root_value stats 02:08 UTC, chain2 02:10 UTC 09-10).
- `rs/data.nosync/net/ckpt/{sfull,srv}.safetensors` (no `.pt`).
- Confidence: high; single seed, single run per arm.
