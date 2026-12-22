---
id: 2026-12-21-mtg-lab-decision-bank
title: Decision bank - what could search gain over c08's top move, and how noisy are its estimates?
area: mtg
kind: probe
status: running
started: 2026-12-21 19:36
ended:
machine: mac
asked_by: agent
recorded: reconstructed (lab queue step, bank_study output in transcript c33f5133; see Sources)
related: [2026-12-21-mtg-lab-ppo-noise]
---

## Question
For sampled c08 decisions, play out each of the likeliest K moves in the same sampled worlds: how much do moves really differ, how
many worlds are needed to tell them apart, how much could picking the best of K gain, and does truncating playouts with the value
net work? Bears on the search/expert-iteration path (play-expert was flat at ~0.501 vs c08) and on the user's "paradigm shift?"
question (c33f5133, 18:06 local).

## Setup
- Code: commit `7000577`: `selfplay/src/bank.rs`, `mtg-play bank`, `mtg/tools/bank_study.py` (cross-fitted: pick on some worlds, score on others).
- Command (`code/queue-steps/cpu-030-bank-c08-1.json`): `mtg-play8 bank --net runs/bridge-play/nets/i01960.safetensors --out
  lab/bank/c08-1.jsonl --games 25 --rates 0.026,0.118,0.245,0.23,0.176 --k 6 --worlds 64 --world-batch 8 --seed 101`, env
  `MTG_FORMAT=set:FDN`, `MTG_HUMAN_DECKS=runs/bridge/decks/current.jsonl`. 17 min on 6 threads; ~0.12 CPU s per playout.
- Analysis: `python3.12 mtg/tools/bank_study.py mtg/data.nosync/lab/bank/c08-1.jsonl` (20:30 local).
- Arms: best-of-K by n worlds vs the net's likeliest move and vs the sampled move. No phase-AI arm.

## Decision rule
none set (found in the sources).

## Results
Piece 1 of 4: 155 roots, 64 worlds, up to 6 moves, 49 decisions per playout. Full output: `results/bank_study-c08-1.txt`.
- Real SD between moves 0.27 margin units vs noise 0.82 per world: ~9 worlds for SNR 1 overall (blocks 5, priority 22).
- Best of K vs the net's likeliest move, all kinds: n=2 +0.38 +-0.66, n=8 +1.97 +-1.88, n=32 **+2.86 +-2.46** points at that decision.
- Truncated at the mover's d-th next turn and scored by the value net (n=32): d=1 +0.09 +-2.52, d=4 +3.76 +-2.67, to the end
  +2.86 +-2.37. One world's noise SD 0.28 (d=1) to 1.14 (end); correlation with the true difference peaks ~0.86 at d=6.
- The net's likeliest move vs the move sampled for the game: -0.54 +-0.88 (no difference).

## Verdict
Preliminary (155 roots): search over c08's top 6 moves could gain a few points per decision, but intervals are as wide as the
effects; at least ~10-20 worlds per decision are needed and playouts truncated 4-6 turns ahead look as good as playing to the end
for less cost. Not enough roots yet to act on.

## Next
Queued at pause (~20:33 local): `cpu/046-bank-c08-2`, `052-bank-c08-3`, `055-bank-c08-4` (same settings). Rerun `bank_study.py`
over all four files.

## Sources
- Certain: `mtg/data.nosync/lab/queue/cpu/030-bank-c08-1.{json,log,done}`; `lab/bank/c08-1.jsonl` (1.9 MB, not copied).
- The bank_study output is copied verbatim from the tool result in transcript `c33f5133-...jsonl` (2026-12-22 01:30 UTC).
