---
id: 2026-12-05-wingspan-ppo-entropy-sweep
title: PPO entropy sweep: entropy bonus 0.03 and 0.05 vs ppo1's 0.01
area: wingspan
kind: run
status: stopped
started: 2026-12-05 20:25
ended: 2026-12-06 02:10
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-ppo1-baseline]
---

<!-- wingspan-backfill -->

## Question

ppo1's evals plateaued around −13 at iterations 400–450, and its policy sharpened fast. Does a larger entropy bonus keep PPO exploring and learn faster? (User: "Yes, entropy sweep", 2026-12-05 20:22 local.)

## Setup

- `train/ppo.py --run ppo-e03 --ent 0.03` and `--run ppo-e05 --ent 0.05`, otherwise ppo1's config, from scratch, 6 collector threads each, alongside ppo1 (`runs/ppo-e0{3,5}/config.json`).

## Decision rule

Logged threshold: +2 points over ppo1 in a 100-iteration bin.

## Results

- **`ppo-entropy-sweep`** (logged 2026-12-06 02:11:05): hypothesis: A larger entropy bonus (0.03, 0.05) keeps PPO exploring and avoids ppo1's slowdown after iter ~400. Flag/setup: `train/ppo.py --ent 0.03 / 0.05 (ppo-e03, ppo-e05), from scratch`. Baseline: ppo1 (--ent 0.01) at matched iterations. Metric: mean eval margin vs bmboucher net per 100-iteration bin. Result: **iters 300-400: -16.4/-17.2/-17.2; 500-600: -12.0/-13.0/-13.8; 700-800: -10.9/-11.7/-11.3 (ppo1/e03/e05)** ± 1.2. Threshold: +2 pt over ppo1 in a bin. Decision: **reject**. Note: Higher entropy keeps the policy looser (norm. entropy 0.43/0.54 vs ~0.3 at iter 700) but learns no faster; both stopped at iter ~710

Eval vs their net by iteration (mean of 100-game evals per window):

| iterations | ppo1 | ppo-e03 | ppo-e05 |
|---|---|---|---|
| 0–100 | -39.4 (4) | -37.1 (4) | -39.3 (4) |
| 100–200 | -24.6 (4) | -23.9 (4) | -25.2 (4) |
| 200–300 | -18.8 (4) | -20.5 (4) | -19.8 (4) |
| 300–400 | -15.0 (4) | -16.0 (4) | -17.0 (4) |
| 400–500 | -13.2 (4) | -14.0 (4) | -14.5 (4) |
| 500–600 | -11.9 (4) | -12.6 (4) | -14.0 (4) |
| 600–700 | -11.8 (4) | -12.1 (4) | -11.8 (4) |
| 700–800 | -12.5 (1) |  |  |

Morning 400-game eval (`reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`)): e03 i700 −11.2 ± 1.2 (win 0.21), e05 i710 −11.3 ± 1.1 (win 0.20).

## Verdict

Rejected. Higher entropy keeps the policy looser (normalised entropy 0.43/0.54 vs ~0.3 at i700) but learns no faster: 0.5–1 point behind ppo1 at equal iterations.

## Next

Both stopped at ~i710. Don't retry larger entropy bonuses for this setup without a new reason.

## Sources

- `wingspan/data.nosync/runs/ppo-e0{3,5}/` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`ppo-entropy-sweep`); `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`).
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 20:22 local).

