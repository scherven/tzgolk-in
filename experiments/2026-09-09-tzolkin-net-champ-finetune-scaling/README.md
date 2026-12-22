---
id: 2026-09-09-tzolkin-net-champ-finetune-scaling
title: Fine-tuning warm-s2053 on 25 / 300 champion games (ft-champ) — how far does a little champion data move the value fit?
area: tzolkin
kind: probe
status: done
started: 2026-09-09 11:00
ended: 2026-09-09 11:30
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N12, N15, N18; transcript c022ad4d subagent a119bbf8; see Sources)
related: [2026-09-09-tzolkin-net-warmstart-value-fit, 2026-09-09-tzolkin-net-warmstart-races, 2026-09-09-tzolkin-net-champion-selfplay-gen0020]
---

## Question
The brief's (d): "what would it take to beat the hand-tuned evaluator?" After N7 showed the problem is the training distribution, the agent asked how much a small amount of champion self-play buys, and whether 400 champion games beat 200,000 warm-start ones.

## Setup
- Code: `train/train.py` with `--init` (committed `2846dda`); commands verbatim in `code/finetune_and_scaling.sh`.
- `ft-champ`: warm-s2053 + **900 steps**, lr 3e-4, batch 512 x4, on the 400-game champion shard with `--holdout 0.25` (28,181 trainable records; 9,394 held-out positions). 3.5 min CPU. `rs/data.nosync/net/ckpt/ft-champ.{pt,safetensors}`.
- Scaling: same recipe, `--holdout` moved to 0.9375 / 0.875 / 0.75 (25 / 50 / 100 games); only the 25-game point (`ft-g25`) and 300-game point are reported in the log.
- Probe: `valprobe` with `VALPROBE_FROM=0.75` on the champion shard.

## Decision rule
None set.

## Results
Held-out champion tail, 9,394 positions (N12):

| evaluator | rmse | r | top-1 |
|---|---|---|---|
| `eval::heuristic` | 0.2555 | +0.6934 | 0.599 |
| warm-s2053 alone / @0.7 | 0.2766 / 0.2509 | +0.621 / +0.698 | 0.524 / 0.592 |
| ft-champ alone | 0.2614 | +0.6590 | 0.559 |
| **ft-champ@0.5** | **0.2436** | **+0.7130** | 0.604 |
| root_value (search) | 0.2353 | +0.7411 | 0.620 |

Share of the 0.0202 gap heuristic → root_value closed (N18): warm-s2053@0.7 23%; **25 games (ft-g25@0.7) 11% — worse than no fine-tune** (196 epochs, memorised: `rel` 0.0021, alone rmse 0.3196, r +0.43); **300 games 59%**.

First policy gradients ever: `pi_place` 1.756→1.564, `pi_beg` 0.997→0.702, `pi_mode` 0.767→0.524 over 900 steps (note: these targets were later found scrambled, see 2026-09-09-tzolkin-net-policy-target-scramble).

Calibration slope (N15): ft-champ 0.98, ft-champ@0.5 0.99 vs heuristic 0.83.

Generation rate measured on the way: champion self-play at **0.68 games/s at 24 in flight** (400 games in 590 s).

## Verdict
400 champion games moved the held-out fit 2.5x as far as the 200,000-game buffer did. The fixed 900-step recipe is a trap at the small end (25 games overfit). Nothing looked saturated at 300 games.

## Next
- ft-champ@0.5 was raced (2026-09-09-tzolkin-net-warmstart-races) and became the strongest agent in `docs/STATUS.md` (+5.07 at 2,048; +1.76 at 8,192).
- The finding led the coordinator to launch 20,000 games of champion self-play (2026-09-09-tzolkin-net-champion-selfplay-gen0020).
- Scale the step count with the data; do not reuse 900 steps on tiny sets.

## Sources
- `rs/docs/FINDINGS-net.md` N12, N15, N16, N18 (commit `2846dda`); `rs/docs/STATUS.md`.
- `c022ad4d-…/subagents/agent-a119bbf8c3e864c70.jsonl` (commands at 14:59 and 15:07 UTC).
- Confidence: high for N12/N18 numbers. The 50- and 100-game points were trained (loop in `code/`) but never reported; their results are lost.
