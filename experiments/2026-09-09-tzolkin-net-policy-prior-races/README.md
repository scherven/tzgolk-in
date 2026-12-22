---
id: 2026-09-09-tzolkin-net-policy-prior-races
title: What the policy head is worth — p2000 prior alone (@1.0), prior + blend, and a uniform-prior control, at 2,048 sims
area: tzolkin
kind: arena
status: done
started: 2026-09-09 17:21
ended: 2026-09-09 21:20
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N32, N33, N33a, N36, N38, N38a, N40, N43, N43a, N44a, N45; race files; transcript c022ad4d subagent a0720a46; see Sources)
related: [2026-09-09-tzolkin-net-policy-target-scramble, 2026-09-09-tzolkin-net-f8-full-vs-champion, 2026-09-09-tzolkin-net-checkpoint-duels]
---

## Question
Brief item (b): what is the policy head worth now that it has real targets? The brief's reasoning: "A net that supplies priors is worth far more than one that supplies values here, because `mcts.rs:1573` currently orders edges with `eval::heuristic` and the whole search is built on priors".

## Setup
- Checkpoint **p2000**: `Arch::SMALL` from random init, 2,000 steps, champion data (`champ-frozen`), fixed slot map, mover-only policy rows, pointer head trained; ~10 min CPU. Durable at `rs/data.nosync/net/ckpt/p2000.{pt,safetensors}`. Training call in `code/launches.sh` (first block).
- Single-variable trick: `@1.0` makes the leaf value exactly `eval::heuristic` while `pri=eval` routes the net's priors into the search, so candidate and baseline differ **only in the prior**.
- Races (`bin3/arena`, `f9789b3`, solo, `--resume`, launches in `code/launches.sh`):
  - `p2-prior`: mcts:2048:p2000@1.0:cp=0.06,pri=eval vs mcts:2048:heuristic:cp=0.06, seed 7000000, conc 10
  - `p8-prior`: same at 8,192/deeper — launched, **dropped at 0 blocks** to free a core (N33a)
  - `f2-full`: mcts:2048:p2000@0.5:cp=0.06,pri=eval vs same baseline
  - `u2-uniform` (control): mcts:2048:heuristic:pri=eval:cp=0.06 — the heuristic backend has no priors, so this is the champion search with a flat prior
- Offline: `valprobe VALPROBE_POLICY=1` on 16,591 policy nodes (N32).

## Decision rule
Arena verdicts read off centred score vs the measured noise floor ±1.39 (s2-control); block is the unit.

## Results
Offline (N32), p2000 vs `Priors::OnePly`, CE per phase: Beg 0.627/0.638, Mode 0.524/0.693, Placing 1.436/1.608, PickWorker 0.801/0.939, Take 0.800/0.820, ExtraDay 0.564/0.734; **ALL 0.877 vs 0.995, top-1 0.661 vs 0.573** (better in every phase). Value: p2000 alone 0.2771 vs heuristic 0.2722; p2000@0.5 0.2603 (N32a). (Probe-set caveat: see 2026-09-09-tzolkin-net-holdout-misaim; N53c confirms SMALL's numbers hold on the real holdout: CE 0.880 vs one-ply 0.988.)

Arena, one baseline, one binary (`results/`):

| candidate (mcts:2048:…:cp=0.06) | what differs from the champion | centred (95% CI) | blocks | win |
|---|---|---|---|---|
| heuristic:pri=eval | prior → uniform | **−21.92 (−23.21, −20.63)** | 78 | 0.000 |
| p2000@1.0,pri=eval | prior → net | **+9.24 (+7.82, +10.66)** | 24 | 0.635 |
| p2000@0.5,pri=eval | prior → net, value → 50/50 blend | **+14.25 (+12.35, +16.15)** | 18 | 0.826 |

Costs: p2-prior 3,529 s user CPU (160 s/block, 304 MB RSS at conc 10); f2-full 3,367 s.

## Verdict
The policy head is the most valuable thing the network supplies: **+9.24 over the champion's own one-ply prior with the leaf value held identical**, on a scale where one-ply is worth +21.9 over uniform. Prior and value contributions look roughly additive (+9.24 prior, ~+5 value, +14.25 both). These are lower bounds: under `Priors::Evaluator` the candidate also loses the one-ply `q_init` offsets (N48).

## Next
Carry the full agent (`p2000@0.5,pri=eval`) to the champion's budget (2026-09-09-tzolkin-net-f8-full-vs-champion). A `Priors` variant that keeps one-ply `q_init` with net priors was named as a free improvement and not built (N48).

## Sources
- `rs/docs/FINDINGS-net.md` N32-N33a, N36, N38, N38a, N40, N43, N43a, N44a, N45, N48 (commits `2105d81`, `e913eb8`).
- `rs/data.nosync/races/{p2-prior,p8-prior,f2-full,u2-uniform}.{jsonl,txt}` (copied to `results/`; recomputed from the JSONL: p2-prior 24 blk +9.237 (+7.815, +10.659); f2-full 18 blk +14.250; u2-uniform 78 blk −21.921).
- `c022ad4d-…/subagents/agent-a0720a46bfcccd2f2.jsonl`.
