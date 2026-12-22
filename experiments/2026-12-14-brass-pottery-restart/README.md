---
id: 2026-12-14-brass-pottery-restart
title: Pottery restart test, does the net skip Pottery III because it is bad or because it never learned it?
area: brass
kind: test
status: done
started: 2026-12-14 14:33
ended: 2026-12-16 00:09
machine: mac
asked_by: user
recorded: reconstructed (pottery-test.log, route files, LEAGUE.md, transcripts 8a8c5622 and d34fba56)
related: [2026-12-09-brass-local-max-probes, 2026-12-14-brass-4p-cont-continuation, 2026-12-16-brass-pottery-oracle]
---

## Question
The user (2026-12-14): "this reminds me of while training tzolkin the ai would refuse to upgrade the agriculture technology. do you think these games are just not balanced or are there subtleties that are being missed? how can we fix this? go deep", then "Yes, set it up". First training run with restarts (D2): start 15% of games from Pottery positions so the net can learn the follow-up.

## Setup
- Code: `dca9645` (`brass/tools/pottery_test.py`, `brass/ai/src/bin/route.rs`, `starts.rs` cells, `brass/ai/campaigns/pottery-s1.json`, `pottery-s2.json`).
- Baseline route probe on 4p-cont i7290 (`results/route-baseline.jsonl`): 4,000 games per row, temperature 1, free vs forced along the Pottery route.
- Runs 4p-pot-a and 4p-pot-b (seeds) and 4p-pot-control, all from `inits/4p-cont-final`, 4 threads each, side by side. Stage 1: 600 iterations, 15% of games start at "Pottery III just built" (5,000 positions from i7100–7239). Stage 2: 1,400 iterations from stage 1's weights, 15% starts split across III just built / III legal / II just gone.
- Held-out positions from i7240–7285; strength: (1 vs 3 × control − control vs 3 × it)/2 at i800–1400, 4,000 deals each.
- Paused 19:31–23:00 Dec 15 at the user's request ("pause all training until tonight at 11pm"); runs stop at fixed iteration counts, so nothing was lost.

## Decision rule
Written in LEAGUE.md before the runs. Per restart run vs control, in both seeds: (1) with III just built, Pottery VP ≥ +2 over control; (2) from "Pottery I just built", forced − free has a 95% CI reaching 0; (3) ≥ 0.02 Pottery III+ per player-game in normal games (mean of 7 checkpoints, stage 2 i800–1400); (4) strength ±0.5 VP counts. If 1 fails in both seeds, the test failed to teach and says nothing about Pottery.

## Results
Baseline (i7290): whole game forced −29.5 ± 0.7 vs free −0.1; III built when free 0.0–0.9%; with III built, seat ends −7.9 VP and 12.0 Pottery VP (of 21 possible for I + III).

| | 4p-pot-a | 4p-pot-b | needs |
|---|---|---|---|
| 1. Pottery VP with III built, vs control | +0.18 | +0.83 | +2 |
| 2. forced − free from Pottery I built | −9.43 ± 0.31 | −9.42 ± 0.31 (control −9.77) | CI reaching 0 |
| 3. Pottery III+ per player-game | 0.0000 | 0.0001 | 0.02 |
| 4. strength vs control | −0.12 | −0.22 | ±0.5 |

From "III just built" the restart nets end −7.85 / −7.36 vs control −8.49 (± 0.39). ~90,000 games from "III just built" in stage 1 and ~40,000 more in stage 2 per run; all of the small gain came in stage 1. `results/pottery-test-verdict.txt`, `results/route-*.jsonl`, `results/pottery-matches.jsonl`, `results/4p-pot-*-fresh.jsonl` (habits).

## Verdict
Rule 1 fails in both seeds: the test failed to teach Pottery III, so it says nothing about whether Pottery III is weak. Learning stalled rather than running out of games, so a bigger dose of the same is unlikely to help.

## Next
Pottery follow-up with search as the oracle ([2026-12-16-brass-pottery-oracle]). The parallel Tzolk'in Architecture test was cancelled before it started (not a Brass record).

## Sources
`brass/data.nosync/runs/4p-pot-*-s1`, `-s2`, `bench/pottery-test.log`, `bench/route-*.jsonl`, `bench/pottery-matches.jsonl`, `habits/4p-pot-*`; `selfplay/LEAGUE.md` "Pottery restart test"; memory `local-maximum-tests.md`; transcript 8a8c5622 (19:01–20:06Z Dec 14, design) and d34fba56 (14:14Z Dec 16, result). High confidence.
