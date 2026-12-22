---
id: 2026-12-05-wingspan-value-fit-c4a
title: Value-fit test on c4a replay: can any training recipe raise value R²?
area: wingspan
kind: test
status: done
started: 2026-12-05 ~18:00
ended: 2026-12-05 19:26
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-c4a-diagnostics, 2026-12-01-wingspan-tier1-value-overfit]
---

<!-- wingspan-backfill -->

## Question

c4a's value head was below its ceiling late in the game. Is it underfit (fixable by training changes) or limited by data and inputs? The user: "do both the value-head fit test and build the ppo baseline" (2026-12-05 17:58 local).

## Setup

- `data.nosync/experiments/value-fit/run.sh` + `eval.py` (copied to `code/`): `train/train.py` arms on c4a replay g0000–g0006, test g0007: base (20k steps = c4a settings), value weight 2, no dropout, per-game weighting, 512×8 net, 60k steps. R² of the real final margin by round.

## Decision rule

Logged threshold: +0.05 R² in round 3 or 4.

## Results

- **`value-fit-c4a`** (logged 2026-12-05 19:26:00): hypothesis: c4a's value head is underfit (R2 0.72/0.86 in rounds 3/4 vs ceiling 0.98/1.00); more value weight, no dropout, per-game weighting, a bigger net or longer training will close the gap. Flag/setup: `train.py arms on c4a replay g0000-g0006, test g0007`. Baseline: base 20k steps (= c4a settings). Metric: R2 of real final margin by round (r1..r4). Result: **all arms 0.23/0.53/0.71/0.85 within 0.01 of base; drop0 slightly worse (0.22/0.51/0.69/0.83); long 60k 0.23/0.53/0.72/0.86** ± 0.01. Threshold: +0.05 R2 in r3 or r4. Decision: **reject**. Note: Not capacity or optimisation: the fit is at the limit of the data/inputs. Value and score heads give identical R2. Gap to ceiling is about the information in the position encoding or the amount/diversity of data, not the training recipe.

`results/eval.txt`:

| arm | r1 | r2 | r3 | r4 | all |
|---|---|---|---|---|---|
| c4a gen 7 | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| base | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| big (512×8) | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| no dropout | 0.22 | 0.51 | 0.69 | 0.83 | 0.52 |
| 60k steps | 0.23 | 0.53 | 0.72 | 0.86 | 0.54 |
| per-game | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| value weight 2 | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| ceiling (c4a-diag) | 0.37 | 0.62 | 0.98 | 1.00 | |

## Verdict

Rejected: no recipe moved R² by more than 0.01. The fit is at the limit of the data or the position encoding, not capacity or optimisation.

## Next

With V1 (`2026-12-01-wingspan-tier1-value-overfit`), the second data set where value-recipe changes did nothing: don't retry recipe tweaks without new data or inputs. Effort moved to PPO.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `value-fit-c4a`; `wingspan/data.nosync/experiments/value-fit/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 17:58 local).

