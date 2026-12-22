---
id: 2026-12-06-wingspan-birdvalue-pilot
title: Bird values by randomised-deal regression: pilot on 20k 4-player core games
area: wingspan
kind: pilot
status: done
started: 2026-12-06 ~21:00
ended: 2026-12-06 22:10
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-bird-ratings-composite, 2026-12-06-wingspan-ppo4-run, 2026-12-06-wingspan-birdvalue-refs]
---

<!-- wingspan-backfill -->

## Question

The user's end goal: "i don't really care about 2-player. my end goal is getting a ranking of birds for 4-player core. let's investigate the best way to do that" (2026-12-06 21:55 local). Method: setup hands are dealt at random, so regressing a seat's final margin on the birds it was dealt gives a causal value per bird. Does that resolve birds from each other (spread ≫ CI) at a feasible number of games?

## Setup

- `tools/bird_value.py collect/rank` (committed `07227a9`, 2026-12-09; ran uncommitted), bird log from `ppo_collect` (`birds-*.jsonl`).
- Agent: the policy of v2-core-c2c gen 25 (the file is named `c2c-gen0025`; it is byte-identical to `runs/v2-core-c2c/nets/gen0025.safetensors`, the 4p core net) in every seat; 20,000 4p core games (`data.nosync/experiments/birdvalue-pilot/c2c-g25`).
- Outcome y = seat score − mean of the other seats; game-clustered CIs.

## Decision rule

none written down beyond "accept if the value spread clearly exceeds the CI".

## Results

- **`birdvalue-pilot`** (logged 2026-12-06 22:10:27): hypothesis: Randomised-deal regression (value of being dealt a bird at setup) resolves 4p core bird values with tens of thousands of games. Flag/setup: ``. Baseline: —. Metric: spread (sd) of dealt values vs their 95% CI. Result: **2.22** ± 0.63, n 20000. Threshold: none. Decision: **accept**. Note: Pilot: 20k 4p core games of c2c gen 25's policy in every seat (tools/bird_value.py collect/rank, data/experiments/birdvalue-pilot). Dealt values span +9.6 (Eastern Kingbird) to -2.2 (Canada Goose), sd 2.2 pt; median 95% CI +-0.63; reliability ~0.98. Blind-draw values per round are noisier (CI ~1.4-1.7, sd 2.1 in round 1 down to 0.7 in round 4). Seat order vs first player: +0.1, +0.3, -0.6. This agent is weak; the ranking itself is for ppo4.

Full ranking: `results/pilot-c2c-g25.md`.

## Verdict

Accept the method: dealt values span +9.6 (Eastern Kingbird) to −2.2 (Canada Goose), sd 2.2 points vs a median CI of ±0.63 (reliability ~0.98) at 20k games. Blind-draw values per round are noisier. The agent is weak, so the ranking itself had to come from a strong 4p agent.

## Next

ppo4 (`2026-12-06-wingspan-ppo4-run`) to produce the strong agent; reference rankings (`2026-12-06-wingspan-birdvalue-refs`); final run (`2026-12-07-wingspan-final-4p-stats`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `birdvalue-pilot`; `wingspan/data.nosync/birdrank/value/pilot-c2c-g25.{json,md}`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-06 21:55 local); memory `training-campaign.md` (2026-12-06 22:04).

