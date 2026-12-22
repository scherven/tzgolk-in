---
id: 2026-12-05-wingspan-ppo1-search-sweep
title: Does MCTS on top of the PPO net add strength? (ppo1 i425, 32/200/800 sims)
area: wingspan
kind: arena
status: done
started: 2026-12-05 ~20:15
ended: 2026-12-05 20:18 (logged); 800-sim arm later
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-ppo1-baseline, 2026-12-05-wingspan-c4a-diagnostics]
---

<!-- wingspan-backfill -->

## Question

For c4a, going from raw policy to 200 sims was worth ~+11 points. Is it the same for the PPO net? (User: "Yes, test search", 2026-12-05 20:13 local.)

## Setup

- `data.nosync/experiments/ppo1-search/sweep.sh` (copied to `code/`): ppo1 iteration 425 vs their net via xarena, raw policy and `mcts:N:NET,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3` for N = 32, 200 (100 pairs) and 800 (50 pairs); paired deals; `--beta 1 --temp 25`.

## Decision rule

Logged threshold: +2 points over the raw policy.

## Results

- **`ppo1-search-sweep`** (logged 2026-12-05 20:18:03): hypothesis: MCTS on top of the PPO net (iter 425) adds strength as it did for c4a (+11 pt from policy to 200 sims). Flag/setup: `xarena mcts:N:ppo1 i00425,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3 vs net`. Baseline: same net, raw policy: -13.3 ± 1.6 (200 games). Metric: paired margin gain over raw policy vs bmboucher net. Result: **32 sims +0.3 ± 1.1; 200 sims +0.7 ± 1.5; 800 sims +0.5 ± 2.5 (100 pairs / 50 for 800)** ± 1.5. Threshold: +2 pt. Decision: **reject**. Note: Search barely helps the PPO net; the policy is sharp (norm. entropy ~0.39) and the value head (CE to sigmoid(margin/25)) is not good enough for search to overrule it. Raw-policy PPO is the strongest agent we have.

## Verdict

Rejected: search adds < 1 point (+0.3/+0.7/+0.5, all CIs span 0). The PPO policy is sharp (normalised entropy ~0.39), and its value head is not good enough for search to overrule it. Raw-policy PPO was our strongest agent.

## Next

Rechecked on the final ppo1 (i3225): +0.2 at 32 sims, +0.8 ± 0.8 at 200 (`2026-12-06-wingspan-ppo1-anneal-final`). All later PPO evals use the raw argmax policy.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `ppo1-search-sweep`; `wingspan/data.nosync/experiments/ppo1-search/` (`sweep.log`). Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 20:13 local).

