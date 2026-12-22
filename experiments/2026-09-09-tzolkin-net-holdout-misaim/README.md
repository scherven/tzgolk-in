---
id: 2026-09-09-tzolkin-net-holdout-misaim
title: The held-out probes were not held out — Buffer.open puts the newest shard first, so VALPROBE_FROM probed training data
area: tzolkin
kind: audit
status: done
started: 2026-09-09 21:45
ended: 2026-09-09 22:30
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N52, N53, N53a-c; valprobe-*.txt; transcript c022ad4d subagent a50a9de5; see Sources)
related: [2026-09-09-tzolkin-net-champ-scratch-value, 2026-09-09-tzolkin-net-main-vs-small, 2026-09-09-tzolkin-net-full-buffer-retrain]
---

## Question
N51's experiment needed a "before" reading on records neither net had seen, so the agent probed `gen0020-007` (written after all training ended). MAIN's policy edge over SMALL fell from 0.048 nats (N42) to 0.004 — while SMALL's own number did not move. Was the earlier probe set really held out?

## Setup
- Code: `train/replay.py` `Buffer.sample_holdout` (raises on a no-holdout buffer), `train/train.py` `evaluate()` / `--eval-every` / `--eval-batches` writing `HELD` lines and `<base>.held.jsonl`, `selftest.py test_holdout_is_disjoint` — all committed in `e913eb8` (N52).
- Probes (`code/probe_sets.sh`): `valprobe` and `VALPROBE_POLICY=1` with p2000 and m8000 on three sets: (1) `gen0020-003` `FROM=0.90` (what N26/N32/N35/N42 used); (2) `gen0020-000` `FROM=0.6143` (the true reserved tail of the 4-shard buffer); (3) all of `gen0020-007`.
- Index check: printed the Buffer's shard order and where `[n_train, n)` falls.

## Decision rule
None preset. A distribution shift would move both nets; only the big net moving signals memorisation.

## Results
Buffer order (N53a): newest shard is index 0; holdout `[688,028, 724,241)` lies in **gen0020-000, the oldest**; `FROM=0.90` on gen0020-003 = global `[300,501, 333,891)`, **inside the training window**. `--holdout`'s help text ("newest records") says the opposite of what the ordering does.

Same checkpoints, three probe sets (N53c; `results/valprobe-*.txt`):

| probe set | SMALL CE | MAIN CE | MAIN edge | SMALL@0.5 rmse | MAIN@0.5 rmse |
|---|---|---|---|---|---|
| gen0020-003 tail (training data) | 0.8780 | 0.8274 | 0.0506 | 0.2603 | 0.2593 |
| gen0020-000 tail (real holdout) | 0.8802 | 0.8792 | 0.0010 | 0.2633 | 0.2637 |
| gen0020-007 (unseen shard) | 0.8775 | 0.8733 | 0.0042 | 0.2605 | 0.2604 |

The training-data row reproduces N42's table to four decimals.

## Verdict
Every "held-out" offline number in N26, N32, N35 and N42 was measured on records the optimiser drew from. SMALL does not overfit (0.003-nat spread across sets), so its offline numbers roughly stand; **MAIN's entire offline advantage was memorisation of 688k records.** The training code was right; the probes were aimed at the wrong file. Arena results (f8-full, f2-full, l8-ladder, p2-prior, u2-uniform, s2-control, m2-main) are untouched.

## Next
- Use `gen0020-007` (or the real tail) as the common holdout from here on; the `HELD` curve in `train.py` is the live check.
- Records whose conclusions this weakens: 2026-09-09-tzolkin-net-champ-scratch-value, 2026-09-09-tzolkin-net-main-vs-small.
- The `--holdout` help text was not corrected in the log; check `train/replay.py` before trusting "newest".

## Sources
- `rs/docs/FINDINGS-net.md` N52, N53, N53a, N53b, N53c (commit `e913eb8`).
- `rs/data.nosync/races/valprobe-{trainingdata,realholdout,shard007-before}*.txt` copied to `results/`.
- `c022ad4d-…/subagents/agent-a50a9de5bbb658e7e.jsonl`.
- Confidence: high.
