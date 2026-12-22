---
id: 2026-09-09-tzolkin-net-f8-full-vs-champion
title: p2000@0.5,pri=eval vs the champion at 8,192 sims (f8-full, 52 pooled blocks) and vs heuristic:full (l8-ladder)
area: tzolkin
kind: arena
status: done
started: 2026-09-09 18:32
ended: 2026-09-09 22:10
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N41, N44, N46-N48, N50a, N56; race files; commit 2105d81 message; see Sources)
related: [2026-09-09-tzolkin-net-policy-prior-races, 2026-09-09-tzolkin-net-main-vs-small]
---

## Question
Brief item (c), the bar: does the network-augmented search beat `mcts:8192:heuristic:deeper` (the champion; +9.21 [+8.60, +9.83] vs heuristic:full on FINAL-LADDER) at matched simulations? And, since the net was trained on games the baseline generated, is the win real strength or opponent modelling?

## Setup
- Binary `bin3/arena` (`f9789b3`, clean tree); pin re-checked at HEAD `2105d81`: `mcts.rs`, `net.rs`, `encode.rs`, rules files byte-identical (N56).
- `f8-full`: `mcts:8192:p2000@0.5:deeper,pri=eval` vs `mcts:8192:heuristic:deeper`, solo, conc 10, seed 8000000; second runner `f8-full-b` on disjoint seeds 8500000, conc 6, pooled by seed with the read-only `pool.py` (verbatim in `code/launches_and_pool_py.sh`).
- `l8-ladder`: same candidate vs `heuristic:full`, conc 8, seed 11000000.
- Effective labels: candidate `mcts8192/…@0.5:pri=eval:cp=0.02`, baseline `mcts8192/heuristic:pt=1:pmin=2:cp=0.02`.

## Decision rule
Brief: beat `eval::heuristic` inside the same search at 8,192; interval clear of zero, block as unit, noise floor ±1.39.

## Results
`f8-full` trajectory: 6 blk +12.43, 10 blk +14.06, 20 blk +13.25, 30 blk +13.20, 40 blk +13.60 (+12.37, +14.83) win 0.831. `f8-full-b` 12 blk +13.13 (+10.47, +15.78).

**Pooled: 52 blocks / 208 games, +13.49 (+12.37, +14.61), win 0.822, cand 62.19 vs base 44.05, 0 aborted** (recomputed from `results/` JSONL). Cost: 7.5 h CPU for 40 blocks (11.3 CPU-min/block).

`l8-ladder`: **8 blocks / 32 games, +20.90 (+17.92, +23.88), win 0.906, raw score 73.00** vs heuristic:full; 5,121 s CPU. On the published ladder the champion is +9.21 and `mcts:32768:heuristic:deeper` +11.83.

## Verdict
**Bar cleared.** A 1.9M-parameter net trained ~10 minutes on 7,793 champion games beats the champion by +13.5 at its own budget — more than the champion beats greedy (+9.21) and more than 4x the simulations buy (+11.83). Against heuristic:full, which generated none of its data, it is +20.9, so it is not opponent modelling (comparison across rules commits/sessions is indicative, and l8 is only 8 blocks). The candidate also forgoes one-ply `q_init` (N48), so this is a lower bound.

## Next
- Champion spec handed to the user: `mcts:8192:data/net/ckpt/p2000.safetensors@0.5:deeper,pri=eval` (N56; coordinator reply 09-10 03:12 UTC). p2000 then generated gen0021 and seeded the self-play ladder (`tzolkin-loop-*` records).
- Commit `2105d81` message quotes 40 blocks +13.59; use the pooled 52-block +13.49.

## Sources
- `rs/docs/FINDINGS-net.md` N41, N44, N46, N46a, N46b, N47, N47a, N48, N50, N56 (commits `2105d81`, `e913eb8`).
- `rs/data.nosync/races/{f8-full,f8-full-b,l8-ladder}.{jsonl,txt}` copied to `results/`.
- `c022ad4d-…/subagents/agent-a0720a46bfcccd2f2.jsonl` (launches 22:25-23:31 UTC); main transcript `c022ad4d-….jsonl` 09-10 03:12 UTC.
- Confidence: high.
