---
id: 2026-12-06-wingspan-ppo1-anneal-final
title: ppo1 lr anneal 3e-4 → 3e-5 (i1714–3214) and the final evaluation (−2.0 vs their net)
area: wingspan
kind: run
status: done
started: 2026-12-06 11:10
ended: 2026-12-06 20:34
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-ppo1-baseline, 2026-12-06-wingspan-ppo1-gap-analysis, 2026-12-06-wingspan-birdvalue-refs]
---

<!-- wingspan-backfill -->

## Question

Does annealing the learning rate close ppo1's remaining gap? It was resumed with the whole machine after the 9 am decision. Then the final net's exact strength, the value of search on top of it, and where the gap is now. User: "check back when ppo1 finishes annealing" (12:26 local), "Stop it", "evaluate" (20:24, 20:26).

## Setup

- ppo1 resumed at i1714 with `--threads 12 --lr-final 3e-5 --anneal-start 1714 --anneal-iters 1500` (`config.json` "changes"); stopped 20:24 at i3232 (SIGINT).
- Final eval: `data.nosync/experiments/ppo1-annealed/` (i3225 vs their net, 200 pairs) and `ppo1-final/run.sh`, `analyse.py` (copied to `code/`): raw policy 1,000 games; search 32/200 sims paired; handover arms 600 games each.

## Decision rule

none set in advance (logged decision "accept" after the fact).

## Results

- **`ppo1-anneal`** (logged 2026-12-06 20:23:44): hypothesis: Linear lr anneal 3e-4 -> 3e-5 over 1500 iterations (from i1714, whole machine) improves ppo1 vs their net. Flag/setup: `--lr-final 3e-5 --anneal-start 1714 --anneal-iters 1500`. Baseline: ppo1 i1700: -6.2 +-1.2 (600 games). Metric: margin vs bmboucher net, raw argmax policy, 400 games. Result: **-1.85** ± 1.17, n 400. Threshold: none. Decision: **accept**. Note: ppo1 i3225 final: -1.8 +-1.2, win share 0.44, scores 86.1 vs 88.0. 100-game eval means per 300-iteration bin: 1500 -6.8, 1800 -6.5, 2100 -4.9, 2400 -4.6, 2700 -2.6, 3000 -2.7 (flattening as lr reached its floor). Annealing ran with the whole GPU after ppo-big/b4 were stopped, so the gain is anneal plus more games (1.5M more). Data: data/experiments/ppo1-annealed/.
- **`ppo1-final-eval`** (logged 2026-12-06 20:34:15): hypothesis: Final annealed ppo1 (i3225): exact strength vs their net, value of search on top, and where the remaining gap sits. Flag/setup: ``. Baseline: ppo1 i1700 gap analysis (ppo1-gap-analysis). Metric: margin vs bmboucher net, paired by deal. Result: **-2.0** ± 1, n 1000. Threshold: none. Decision: **info**. Note: Raw policy -2.0 +-1.0 (1000 games, win 0.45, 85.8 vs 87.8). Search paired gains: 32 sims +0.2 +-0.4, 200 sims +0.8 +-0.8 (300 games, -1.3, win 0.47). Gap (their net plays part of our seat, 600 games each): all +2.0 +-1.3, gather +0.6, r1 -0.2, r1-2 +0.1, r1-3 +0.7 +-1.3. Rounds 1-2 are now level with their net; the leftover ~2 points sit mostly in rounds 3-4 (round 4 ~1.3), but every arm CI is ~1.3 so this is suggestive only. Data: data/experiments/ppo1-final/.

Eval curve across the anneal (100-game evals):

| iterations | ppo1 |
|---|---|
| 0–300 | -27.6 (12) |
| 300–600 | -13.4 (12) |
| 600–900 | -10.8 (12) |
| 900–1200 | -9.2 (12) |
| 1200–1500 | -7.9 (12) |
| 1500–1800 | -6.8 (12) |
| 1800–2100 | -6.6 (12) |
| 2100–2400 | -4.7 (12) |
| 2400–2700 | -4.6 (12) |
| 2700–3000 | -2.6 (12) |
| 3000–3300 | -2.6 (9) |

## Verdict

Accept: −6.2 → −1.8 ± 1.2 (400 games) and −2.0 ± 1.0 (1,000 games, win 0.45, 85.8 vs 87.8). This is confounded: the anneal ran with the whole GPU and 1.5M more games, so the gain is anneal plus training. Search still adds < 1 point. Rounds 1–2 are now level; the leftover ~2 points sit mostly in rounds 3–4, but every arm's CI is ~1.3, so that is only suggestive.

## Next

ppo1 i3230 was used for the 2-player bird-value reference (`2026-12-06-wingspan-birdvalue-refs`). The user then dropped 2-player: "i don't really care about 2-player. my end goal is getting a ranking of birds for 4-player core" (2026-12-06 21:55) → `2026-12-06-wingspan-ppo4-run`. The PPO code was committed as `f6ebb53` and pushed at the user's request ("Push it", 2026-12-06 16:26 local).

## Sources

- `wingspan/data.nosync/runs/ppo1/{config.json,log.jsonl,eval/}`, `data.nosync/experiments/{ppo1-annealed,ppo1-final}/` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`ppo1-anneal`, `ppo1-final-eval`).
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-06 local); memory `training-campaign.md`.

