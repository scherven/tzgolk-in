---
id: 2026-12-05-wingspan-ppo1-baseline
title: ppo1: policy-only PPO self-play with a margin reward, no search (2-player core)
area: wingspan
kind: run
status: done
started: 2026-12-05 18:05
ended: 2026-12-06 11:08 (main line continues in the anneal record)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-c4a-margin-target-run, 2026-12-05-wingspan-ppo1-search-sweep, 2026-12-05-wingspan-ppo-entropy-sweep, 2026-12-06-wingspan-ppo-big-b4, 2026-12-06-wingspan-ppo1-anneal-final]
---

<!-- wingspan-backfill -->

## Question

After c4a: "i'm also not against trying ppo" (2026-12-05 16:59 local), "do both the value-head fit test and build the ppo aseline" (17:58). Does pure self-play by sampling the policy (no search), with a margin reward, learn faster than the MCTS ladder? (`reports/Self play setups for board games.md`, P2.)

## Setup

- Code: `train/ppo.py` + `src/bin/ppo_collect.rs` (committed `f6ebb53`, 2026-12-06; ran uncommitted until then).
- `runs/ppo1/config.json`: 1,000 games/iteration, PPO clip 0.2, 3 epochs, minibatch 4096, entropy 0.01, GAE 0.95 on margin/100, score head as critic, lr 3e-4, 20% of games vs a past net (every 10th iteration), w256b6, 10 threads, mps; eval every 25 iterations: argmax policy vs their net, 50 pairs (100 games).
- Command: `nohup python3 train/ppo.py --run ppo1 >> data/runs/ppo1.out 2>&1 &` (resumes from `state.pt`).
- Uncommitted commands recovered from the session transcript: `code/transcript_ppo_launch_cmds.sh` (the ppo1 / ppo-e03 / ppo-e05 launch commands).

## Decision rule

none set for the run itself; compared with c4a (raw policy −29.1, 200-sim search −18.2).

## Results

- **`ppo1-baseline`** (logged 2026-12-05 19:26:00): hypothesis: Policy-only PPO self-play (margin reward, no search) learns faster than MCTS self-play on Wingspan 2p core. Flag/setup: `train/ppo.py --run ppo1 --games 1000 --ent 0.01`. Baseline: c4a: raw policy -29.1, 200-sim search -18.2 vs bmboucher net. Metric: argmax policy margin vs bmboucher net, 100 games. Result: **-19.1 at iter 275 (275k games, ~1.4 h); -49.2 i25, -32.4 i100, -22.9 i200, -18.5 i225** ± 2.9. Threshold: none. Decision: **measured**. Note: Raw policy already matches c4a with 200-sim search; still climbing slowly

Eval vs their net (mean margin of the 100-game evals in each window; number of evals in brackets), through iteration 1700, before the anneal:

| iterations | ppo1 |
|---|---|
| 0–100 | -39.4 (4) |
| 100–200 | -24.6 (4) |
| 200–300 | -18.8 (4) |
| 300–400 | -15.0 (4) |
| 400–500 | -13.2 (4) |
| 500–600 | -11.9 (4) |
| 600–700 | -11.8 (4) |
| 700–800 | -10.4 (4) |
| 800–900 | -10.2 (4) |
| 900–1000 | -9.7 (4) |
| 1000–1100 | -9.6 (4) |
| 1100–1200 | -8.4 (4) |
| 1200–1300 | -8.4 (4) |
| 1300–1400 | -8.0 (4) |
| 1400–1500 | -7.4 (4) |
| 1500–1600 | -7.2 (4) |
| 1600–1700 | -6.9 (4) |

Morning eval (400 games, `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`)): ppo1 i1473 −7.2 ± 1.2, win share 0.32, scores 80.2 vs 87.4.

## Verdict

PPO was much faster and better. Its raw policy matched c4a's 200-sim search after ~1.4 h (−19.1 at i275) and reached −7.2 by i1473 (1.47M games), still improving by about 1 point per 200k games. It became the main line.

## Next

User chose "1 4 5" at 9 am on 2026-12-06 (11:06 local): ppo1 as main line, stop ppo-big/b4, gap analysis. Continued in `2026-12-06-wingspan-ppo1-anneal-final`. Variants: `2026-12-05-wingspan-ppo-entropy-sweep`, `2026-12-06-wingspan-ppo-big-b4`.

## Sources

- `wingspan/data.nosync/runs/ppo1/{config.json,log.jsonl,eval/}`, `runs/ppo1.out` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`ppo1-baseline`).
- `reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`); session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 16:59, 17:58; 2026-12-06 11:06 local); memory `training-campaign.md`.

