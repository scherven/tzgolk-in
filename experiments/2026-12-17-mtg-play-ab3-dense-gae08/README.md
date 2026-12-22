---
id: 2026-12-17-mtg-play-ab3-dense-gae08
title: Dense critic replicated at seed 3, and GAE lambda 0.95 vs 0.8
area: mtg
kind: test
status: done
started: 2026-12-17 13:54
ended: 2026-12-17 16:00
machine: pc
asked_by: user
recorded: reconstructed (run mirrors and committed PC report)
related: [2026-12-17-mtg-critic-fix-ab, 2026-12-17-mtg-play-ladder, 2026-12-17-mtg-fdn-play-gena, 2026-12-18-mtg-bridge-run]
---

## Question
Does the Mac's dense critic replicate on another seed and computer, and is a lower GAE λ better once the critic is useful?

## Setup
- Code: 72a8203 (`--critic-dense`), a8e70bf (`--value-detach`).
- Runs (PC, seed 3, 60 iterations × 1,000 games, 8 threads each, started together; configs in `results/`): `fdn-ab3-dense` (λ 0.95) and `fdn-ab3-dense-gae08` (λ 0.8), both with `--value-window 20 --value-holdout 0.1 --value-detach --critic-dense 64 --adv-fallback 0`.
- Evals: 2,000-game arenas vs heuristic, vs `mac-play-dense` i00060, and head to head.
- The Mac mirror has config, ppo.log and nets only (no log.jsonl/status).

## Decision rule
none set.

## Results

| run | vs heuristic | vs mac-play-dense i60 | held-out critic EV 1–20 / 21–40 / 41–60 | entropy 41–60 |
|---|---|---|---|---|
| ab3-dense (λ 0.95) | 0.685 | 0.527 | +0.30 / +0.36 / +0.38 | 0.59 |
| ab3-dense-gae08 (λ 0.8) | **0.715** | **0.579** | +0.33 / +0.38 / +0.35 | 0.43 |

Head to head λ 0.95 vs λ 0.8: 0.455 ± 0.017.

## Verdict
The dense critic replicates (fit ≈ held-out EV, fallback never triggers). λ 0.8 is better once the critic is useful (+3 vs heuristic, 54.5% head to head). One seed per arm, matched.

## Next
`fdn-ab3-dense-gae08` i00060 ("gae08") became the best play net (ladder Elo +161), the scorer labeller, the init of `fdn-play-gena` and of `bridge-play`. Recommended default: `--value-detach --critic-dense 64 --gae 0.8`.

## Sources
- `reports/PC experiments 2026-12-17.md` "Batch 3".
- Mirrors `mtg/data.nosync/runs/fdn-ab3-dense*/` (config, ppo.log, nets).
- Confidence: high for the numbers (report); end time inferred from gena's start.
