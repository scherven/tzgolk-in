---
id: 2026-09-09-tzolkin-net-warmstart-value-fit
title: Warm-start value fit (warm-s2053) — beats eval::heuristic on the buffer, loses on champion positions; the blend knob
area: tzolkin
kind: probe
status: done
started: 2026-09-09 10:40
ended: 2026-09-09 11:10
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N6-N10, N15; transcript c022ad4d subagent a119bbf8; see Sources)
related: [2026-09-09-tzolkin-net-warmstart-buffer-audit, 2026-09-09-tzolkin-net-champ-finetune-scaling, 2026-09-09-tzolkin-net-warmstart-races]
---

## Question
Can a value head trained on the warm-start buffer predict outcomes better than the hand-tuned `eval::heuristic`, and does that hold on the positions a champion search actually visits? Part (c)/(d) of the "Train the network" brief: the net "has to beat `eval::heuristic` as an evaluator inside the same search to be worth anything".

## Setup
- Code: `train/train.py` + `train/replay.py` `--holdout FRAC` (whole-game tail never sampled), `src/record.rs` additive `NetBatch::blend` and `PATH.safetensors@LAMBDA` spec suffix, `valprobe` `VALPROBE_FROM`, calibration slope — all committed in `2846dda`. Verbatim commands in `code/train_and_probe.sh`.
- Training: `Arch::SMALL`, lr 2e-3, batch 1024 x4 perspective, `--holdout 0.02`, on 21.1M trainable records of `data/replay`; requested 20,000 steps, stopped by Ctrl-C at **2,053** because `rel` plateaued (0.0570 @250, 0.0516 @1,000, 0.0513 @2,000). Checkpoint `warm-s2053` (`rs/data.nosync/net/ckpt/warm-s2053.{pt,safetensors}`).
- Champion probe set: `selfplay --agent mcts:8192:heuristic:deeper --games 400 --gen 10 --concurrency 24` into the scratchpad (`champ-replay`); first snapshot 6,327 records (~60 games), full shard 37,575 records.
- Probe: `valprobe` rmse/r/top-1 vs `z_rel`.

## Decision rule
None numeric; the brief's bar was beating `eval::heuristic` inside the search (tested by 2026-09-09-tzolkin-net-warmstart-races).

## Results
Buffer holdout (`VALPROBE_FROM=0.98`, 40,057 positions, N10): `eval::heuristic` 0.2924 / r +0.754; **warm-s2053 0.2688 / r +0.798**; root_value 0.3327. (A 1,000-step net already scored 0.2667 vs 0.2927, N6.)

Same evaluators on champion self-play (N7, first snapshot 6,327 records):

| evaluator | rmse on buffer | rmse on champion positions |
|---|---|---|
| `eval::heuristic` | 0.2927 | **0.2614** |
| SMALL net, 1,000 steps | **0.2667** | 0.2894 |
| `root_value` | 0.3297 (old heuristic) | 0.2413 (8,192-sim search backup) |

Champion shard: mean score +33.7 vs −14.7; phases Beg 11 / Mode 14 / Placing 23 / PickWorker 26 / Take 19 / ExtraDay 7%; 100% `TREE_EDGE` policy targets.

λ sweep (weight on heuristic), warm-s2053 on the whole 37,575-record champion shard (N10): @1.0 0.26166 (reproduces heuristic exactly), @0.8 0.25736, **@0.7 0.25674**, @0.6 0.25717, @0.5 0.25867, @0.0 0.28093; root_value 0.24076.

Calibration slope on champion holdout (N15): heuristic 0.83 (over-confident ~20%), warm-s2053 0.82, root_value 0.89.

## Verdict
**The ordering flips**: the buffer-trained net is a better predictor on the buffer and a clearly worse one (−0.028 rmse) on champion positions. The buffer's provenance, not its decodability, is the problem. The only place it pays is as a 30% term in a blend (@0.7), which takes about a third of the 0.016 gap between the best static evaluator and the search's own backed-up value.

## Next
Fine-tune on the 400 champion games (2026-09-09-tzolkin-net-champ-finetune-scaling) and race warm-s2053 / the blend inside the search (2026-09-09-tzolkin-net-warmstart-races). The blend knob became the standard `@0.5` of every later agent spec.

## Sources
- `rs/docs/FINDINGS-net.md` N6, N7, N7a, N8, N10, N15 (commit `2846dda`).
- `c022ad4d-…/subagents/agent-a119bbf8c3e864c70.jsonl` for the commands.
- Confidence: high. N6's first table was measured before the holdout existed ("~95% out of sample by luck"); N10's table is properly held out.
