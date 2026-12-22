---
id: 2026-12-16-mtg-fdn-draft-1
title: First FDN draft PPO run against the 17Lands deck model (fdn-draft-1)
area: mtg
kind: run
status: done
started: 2026-12-16 23:24
ended: 2026-12-17 08:24
machine: mac
asked_by: user
recorded: reconstructed (run folder and session transcript)
related: [2026-12-16-mtg-fdn-pick-pretrain, 2026-12-17-mtg-deck-model-check, 2026-12-17-mtg-draft-reward-ab]
---

## Question
Does draft PPO from the pretrained pick net, rewarded by the 17Lands deck-strength model, make a better drafter? The user: "start 9 hours of draft training here" (12-16 23:24).

## Setup
- Code: `selfplay/train/ppo.py`, release `mtg-draft` at about bc0f838; reward = deck model v1 (`mtg/data.nosync/human/fdn-deck-model.json` at the time, later saved as `fdn-deck-model.v1.json`).
- Run: `mtg/data.nosync/runs/fdn-draft-1`, 8 players, 1,000 drafts/iteration, init `pretrain/fdn-pick/state.pt`, lr 3e-4, ent 0.01, 14 threads, MPS, seed 1, eval every 25 (100 deals) vs heuristic and a past net, `--stop-at` 9 h. Config in `results/run-config.json`.
- Measures: `mtg/tools/run_analyze.py` (human-pick top-1 on held-out picks, Spearman vs 17Lands ATA, colour mix).

## Decision rule
none set.

## Results
2,132 iterations, ~15 s each, stopped on the clock at 08:24.

| Matchup (8-seat; even = 12.5%) | Win rate |
|---|---|
| i25 vs i10 | 20.7% |
| i300+ vs i100 | 12–15% |
| i1000+ vs i1000 | 11–14% |

- vs heuristic bot ~97% from the first eval to the last (no signal).
- Human-pick top-1 66.2% → 43.8%; ATA ρ 0.85 → 0.64; one-colour decks 7% → 15%.
- Parity drift to ~1.2e-3 from about 04:10 (above the 6e-6 start; judged not causal).

## Verdict
No useful learning after ~25 iterations, and the drafter drifted away from human drafting. The reward (deck model) was the suspected cause, which led straight to the deck-model check. Keep using the pretrained pick net; nothing from this run replaced it.

## Next
`2026-12-17-mtg-deck-model-check` → reward fix d1aec5e (shape terms and a human-like builder) → `2026-12-17-mtg-draft-reward-ab`.

## Sources
- `mtg/data.nosync/runs/fdn-draft-1/` (config, status, log.jsonl tail, eval/, ppo.out).
- Transcript `4a81ad7f-…jsonl`: user 12-16 23:24 and 12-17 09:29; assistant summary 12-17 09:29 local (the tables above).
- Confidence: high for the run facts; the eval tables come from the assistant's summary of `eval/`, not re-derived here.
