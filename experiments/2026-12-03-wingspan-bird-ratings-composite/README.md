---
id: 2026-12-03-wingspan-bird-ratings-composite
title: First bird ratings: search-preference composite (bird_rank.py) for v2a gen 12 and v2-core-c2c gen 25
area: wingspan
kind: analysis
status: done
started: 2026-12-03 ~11:30
ended: 2026-12-04 10:49
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-v2a-run, 2026-12-03-wingspan-v2-core-c2c-run, 2026-12-06-wingspan-birdvalue-pilot]
---

<!-- wingspan-backfill -->

## Question

The user: "can we generate like a power ranking on each bird (how good the AI ranks the bird, out of 100 points, maybe with multiple scales if you drill into it), and then show those on the bird cards when you hover?" (2026-12-03 11:22 local). Then: "run another thousand games and see how much drift there is … how long would 10,000 games take?" (17:19). Then: "I'd like them to be run on core. Do we have a workable 4-player core net?" (17:56).

## Setup

- Code: `tools/bird_rank.py` (`ced3ea9`; drift/merge `6ef34e4`; per set `8acc117`), `src/bin/birdrank.rs`.
- Method: the net's search in every seat; per bird, percentiles of play (visit share when playable), value (expected outcome after playing it), keep (kept at setup), draft (tray visit share) and results (final utility of its owner); overall = weighted mean (30/25/15/15/15).
- Batches: v2a gen 12 (all sets, `mcts:100`, 1,000 games; a second independent 1,000 = `gen0012-b`; merged 2k); v2-core-c2c gen 25 (core, 10,000 games).

## Decision rule

none set (drift between two independent batches was the reliability check).

## Results

| rating | sets | games | birds | made |
|---|---|---|---|---|
| v2a gen0012 | all | 1,000 | 707 | 2026-12-03 12:58 |
| v2a gen0012-2k (merged with gen0012-b) | all | 2,000 | 707 | 2026-12-03 17:35 |
| v2-core-c2c gen0025 | core | 10,000 | 180 | 2026-12-04 10:49 |

Drift between the two v2a 1,000-game batches (`results/drift-gen0012-vs-gen0012-b.json`): overall Spearman 0.943, mean |Δ| 7.4 percentile points, 75% within 10; per scale play 0.955, value 0.846, keep 0.752, draft 0.978, results 0.469; top-10 overlap 6/10, bottom-10 1/10. Largest moves: Black Woodpecker 58→16, Common Tern 3→34.

## Verdict

Usable for a hover rating, but it measures what the search *prefers*, not what a bird is worth. Later, causal dealt-value rankings from strong agents agreed with neither this composite (v2-core-c2c gen 25 vs ppo1-2p Spearman 0.23, vs bmb-2p 0.15, vs ppo4-final 0.36: `2026-12-06-wingspan-birdvalue-refs`).

## Next

Superseded by the randomised-deal regression (`tools/bird_value.py`): `2026-12-06-wingspan-birdvalue-pilot` → `2026-12-07-wingspan-final-4p-stats`. Don't use the composite as a bird value.

## Sources

- `wingspan/data.nosync/birdrank/index.json`, `birdrank/v2a/drift-gen0012-vs-gen0012-b.json`, play logs (certain).
- session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-03 11:22, 17:19, 17:56 local); `wingspan/RUNS.md` "Bird ratings per card set".

