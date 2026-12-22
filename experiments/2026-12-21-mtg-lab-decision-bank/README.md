---
id: 2026-12-21-mtg-lab-decision-bank
title: Decision bank - what could search gain over c08's top move, and how noisy are its estimates?
area: mtg
kind: probe
status: stopped
started: 2026-12-21 19:36
ended: 2026-12-22 00:29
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
Piece 1 of 4: 155 roots, 64 worlds, up to 6 moves, 49 decisions per playout. Full output: `results/bank_study-c08-1.txt`
(rerun 2026-12-21 21:27).

**Correction:** until 21:27 on 2026-12-21 `bank_study.py` counted a win as +1 instead of +2 margin, so every gain it printed, and the
first version of this record, was twice too big. The numbers below are right; ratios (noise, worlds needed, correlations) never changed.

- Real SD between moves 0.27 margin units (a win is +2, a loss -2) vs noise 0.82 per world: ~9 worlds for SNR 1 overall (blocks 5,
  priority 22).
- Best of K vs the net's likeliest move, all kinds, points of win rate at that decision: n=2 +0.19 +-0.33, n=8 +0.98 +-0.94, n=32
  **+1.43 +-1.23**.
- Stopped at the mover's d-th next turn and scored by the value net (n=32): d=1 +0.04 +-1.26, d=4 **+1.88 +-1.33**, to the end +1.43
  +-1.18. One world's noise SD 0.28 (d=1), 0.50 (d=4), 1.14 (end); correlation with the true difference peaks ~0.86 at d=6.
- The net's likeliest move vs the move sampled for the game: -0.27 +-0.44 (no difference).

## Verdict
Preliminary (155 roots): search over c08's top 6 moves gains 1-2 points per decision, with intervals nearly as wide as the effect; at least
~10-20 worlds per decision are needed when playing to the end. Playouts that stop 4-6 turns ahead look as good for about a fifth of the
noise and less time. Not enough roots yet to act on.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (three more banks of c08's decisions) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Queued: `cpu/043-bank-c08-2` to `-4` (moved forward 21:30) (same settings). Rerun `bank_study.py`
over all four files.

## Sources
- Certain: `mtg/data.nosync/lab/queue/cpu/030-bank-c08-1.{json,log,done}`; `lab/bank/c08-1.jsonl` (1.9 MB, not copied).
- The bank_study output is copied verbatim from the tool result in transcript `c33f5133-...jsonl` (2026-12-22 01:30 UTC).
