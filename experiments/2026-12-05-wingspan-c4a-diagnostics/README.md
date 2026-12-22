---
id: 2026-12-05-wingspan-c4a-diagnostics
title: c4a diagnostics: policy collapse check, sims sweep, finish noise, value R² vs ceiling, Q gaps
area: wingspan
kind: analysis
status: done
started: 2026-12-05 ~16:45
ended: 2026-12-05 17:52
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-c4a-margin-target-run, 2026-12-05-wingspan-value-fit-c4a]
---

<!-- wingspan-backfill -->

## Question

c4a flattened at −18. The user asked "what do you mean by exploration?" and "Run the diagnostics" (2026-12-05 16:58, 17:10 local). Is the bottleneck exploration (policy collapsing early), search, value noise or value fit?

## Setup

- explore-check: `data.nosync/experiments/explore-check/analyse.py` on xarena --shadow logs (c4a gen 4 vs c3b gen 9): our prior and visit share on their net's choice, normalised prior entropy by round; 16,270 decisions.
- `src/bin/diag.rs` (committed `f6ebb53`) on c4a gen 7: 120 self-play games, 1,036 positions, 4 searches + 8 reseeded finishes each (`c4a-diag/diag.sh`); xarena sims sweep policy/8/32/200/800 (`c4a-diag/sweep.sh`); analysis `c4a-diag/analyse.py`. All three copied to `code/`.

## Decision rule

explore-check (logged): collapse if round-1 normalised entropy is well below later rounds and their engine moves get near-zero prior.

## Results

- **`explore-check-c4a4`** (logged 2026-12-05 17:00:36): hypothesis: Self-play misses the engine opening because our policy collapses early and the search never visits engine moves. Flag/setup: `data/experiments/explore-check/analyse.py on xarena --shadow logs`. Baseline: c3b gen9. Metric: our raw prior and visit share on their net's choice, normalised prior entropy, by round. Result: **0.99** ± 0.01, n 16270. Threshold: round-1 normalised entropy well below later rounds and near-zero prior on their engine moves. Decision: **reject**. Note: Opposite of collapse: c4a gen4 priors are nearly uniform (normalised entropy 0.99 every round; c3b gen9 0.90-0.95). Their choice gets prior 0.38 vs uniform 0.34 and 40% of visits in round 1; their brown-bird picks 0.29 vs 0.24 uniform, tuck birds 0.30 vs 0.25. Search Q values sit within ~0.01 of each other. The search does visit engine moves; it cannot tell they are better. Bottleneck is the value signal (noisy outcomes, small data), not exploration.
- **`c4a-diagnostics`** (logged 2026-12-05 17:52:55): hypothesis: Checklist diagnostics on c4a gen 4 locate the bottleneck: noise, value fit, search decisiveness or target sharpness. Flag/setup: `src/bin/diag.rs (120 self-play games, 1036 positions, 4 searches + 8 reseeded finishes each); xarena sims sweep`. Baseline: -. Metric: sims sweep margin; finish sd; value R2 vs ceiling; top-2 Q gap vs its noise; KL(target|prior). Result: **-18.2** ± 2, n 1036. Threshold: -. Decision: **measured**. Note: Sims sweep vs their net: policy -29.1, 8 -30.1, 32 -24.0, 200 -18.2, 800 -16.1. One finish sd 8.0/6.3/4.0/1.9 pts by round; position explains 37/62/98/100% of result variance. Value R2 0.17/0.42/0.67/0.75 vs ceiling 0.37/0.62/0.98/1.00 (late-game gap is fit, not noise). Top-2 Q gap 0.6-0.9 pt vs its own noise 0.3-0.8 (ratio 0.8-1.4); independent searches pick the same best move 74-82%. Visit target barely sharper than prior: KL 0.004-0.008, top share 0.43 vs 0.39. Determinizer/encoder hidden-info tests pass.

Raw logs: `results/diag.log`, `results/sweep.log`.

## Verdict

Not exploration: c4a's priors are nearly uniform (entropy 0.99) and search visits their engine moves; it cannot tell they are better (Q values within ~0.01). Search helps a lot here (policy −29.1 → 800 sims −16.1), but the visit target is barely sharper than the prior (KL 0.004–0.008), so self-play learns slowly. Late-game value R² is below its ceiling (0.67/0.75 vs 0.98/1.00 in rounds 3–4). The bottleneck is the value signal (noisy outcomes, little data).

## Next

Value-fit test (`2026-12-05-wingspan-value-fit-c4a`) and the PPO baseline (`2026-12-05-wingspan-ppo1-baseline`). The "target sharper than prior" check became a `TRAINING_LESSONS.md` section.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `explore-check-c4a4`, `c4a-diagnostics`; `wingspan/data.nosync/experiments/{explore-check,c4a-diag}/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 16:58–17:10 local).

