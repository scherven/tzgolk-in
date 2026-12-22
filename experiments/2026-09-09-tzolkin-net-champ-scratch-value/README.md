---
id: 2026-09-09-tzolkin-net-champ-scratch-value
title: Train SMALL from scratch on champion self-play — does N7's ordering flip back? (plus the new-pin noise floor)
area: tzolkin
kind: probe
status: done
started: 2026-09-09 16:38
ended: 2026-09-09 17:30
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N23-N27; transcript c022ad4d subagent a0720a46; see Sources)
related: [2026-09-09-tzolkin-net-warmstart-value-fit, 2026-09-09-tzolkin-net-champion-selfplay-gen0020, 2026-09-09-tzolkin-net-holdout-misaim]
---

## Question
Brief "Train on champion self-play" (09-09 20:37 UTC), item (a): "Train on the champion data and see whether the ordering that flipped in N7 flips back."

## Setup
- New pin `bin3/` at `f9789b3`, clean tree (arena `7c216f6f…`, selfplay `5e5fc38a…`, valprobe `d8206ce6…`). The old `0fd36d9` pin was declared invalid for new comparisons because `9bfcb6e` changed rules under it (N23).
- Fixed test set `champ-frozen`: hard links to the four sealed shards `gen0020-000..003` + frozen manifest (724,241 records, 7,793 games) — `code/champ_frozen_snapshot.sh`.
- Training `ch-scratch`: `Arch::SMALL` from random init, lr 2e-3, batch 1024 x4, `--holdout 0.05`, 12,000 steps planned; probed at step 1,000 (`code/train_and_control.sh`).
- Probe: `valprobe` with `VALPROBE_FROM=0.90` on `gen0020-003` (33,390 positions) — **later shown to be training data, see Verdict**.
- Control `s2-control`: mcts:512:heuristic vs itself, solo, 50 blocks, `--concurrency 8`, seed 3000000; `race.sh`/`summ.py` in `code/race_sh_and_summ_py.sh`.

## Decision rule
None numeric; the question was the sign of (net rmse − heuristic rmse) on champion positions.

## Results
- `--verify` on all four shards OK, rules 1, totals match manifest (N24).
- s2-control (N25, `results/s2-control.*`): **−0.016 (−1.42, +1.39)** at 50 blocks; win 0.305 (0.253, 0.357) — the win rate sits marginally above its 0.25 null on a self-race, so verdicts are read off centred score only.
- Step 1,000 (N26):

| evaluator | rmse | r | top-1 | slope |
|---|---|---|---|---|
| `eval::heuristic` | 0.2722 | +0.6757 | 0.587 | 0.81 |
| **net alone** | **0.2659** | +0.6829 | 0.598 | 1.15 |
| **net@0.5** | **0.2577** | +0.7013 | 0.604 | 1.02 |
| root_value | 0.2527 | +0.7213 | 0.625 | 0.88 |

Net alone closes 32% of the 0.0195 heuristic→root_value gap, @0.5 74%.
- Ops (N27): an arena at `nice -n 14` beside the generator got 83.5% of one core and zero blocks; one arena at `--concurrency 6` = 122 MB RSS.

## Verdict
As recorded: the ordering flipped back at step 1,000 — trained on champion data the net beats `eval::heuristic` outright. **Caveat added by N53 (same night):** `VALPROBE_FROM=0.90` on `gen0020-003` lay inside the training window, so these margins are training-set numbers. On honest held-out data (N53c) SMALL scores the same as here (it was not overfitting) — so the qualitative flip probably stands, but the rmse margins are not generalisation margins. Also, this net's policy targets were scrambled (2026-09-09-tzolkin-net-policy-target-scramble), which is why its value head looked better than later nets.

## Next
Policy probe → scramble bug (2026-09-09-tzolkin-net-policy-target-scramble).

## Sources
- `rs/docs/FINDINGS-net.md` N23-N27, N53 (commits `2105d81`, `e913eb8`).
- `c022ad4d-…/subagents/agent-a0720a46bfcccd2f2.jsonl` (20:39-20:46 UTC calls).
- `rs/data.nosync/races/s2-control.{jsonl,txt}` (copied).
- Confidence: high for numbers; their interpretation is qualified by N53.
