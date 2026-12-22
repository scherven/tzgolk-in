---
id: 2026-12-01-wingspan-leaf-mix
title: Leaf mix: how much playout vs net value to blend at MCTS leaves
area: wingspan
kind: arena
status: done
started: 2026-12-01 ~19:55
ended: 2026-12-02 09:07
machine: mac
asked_by: agent
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-tier1-loo-reference, 2026-12-01-wingspan-i4-greedy3-playouts, 2026-12-03-wingspan-c2-offline-size-valueq]
---

<!-- wingspan-backfill -->

## Question

The proof run showed the net's value alone loses to one random playout. Is `mix` 0.5 (half playout, half net value at each leaf) the right blend? Less playout (0.25, 0) is cheaper, so it was also tested at equal time; more playout (0.75, 1) was tested after "less was worse".

## Setup

- `mcts:200:<ref>,mix=M` vs `mcts:200:<ref>,mix=0.5`, 200 blocks, 4p all sets (`queue_tier2.py`, `queue_extra.py`). Logged commits `ad0a8ea`; `b9395ab`; `f4aae22`.

## Decision rule

Keep a different mix only if utility > 0.25 by its CI.

## Results

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `T2-mix-mix0.25` | `mcts:200:<ref>,mix=0.25` | `mcts:200:<ref>,mix=0.5` | 0.203 ± 0.023 | 0.202 ± 0.026 | -3.79 ± 1.08 | 200 (800) | drop |
| `T2-mix-mix0-eqsims` | `mcts:200:<ref>,mix=0` | `mcts:200:<ref>,mix=0.5` | 0.037 ± 0.01 | 0.028 ± 0.011 | -17.25 ± 1.16 | 200 (800) | drop |
| `T2-mix-mix0-eqtime` | `mcts:1478:<ref>,mix=0` | `mcts:200:<ref>,mix=0.5` | 0.048 ± 0.012 | 0.04 ± 0.014 | -16.72 ± 1.12 | 200 (800) | drop |
| `T2x-mix-mix0.75` | `mcts:200:<ref>,mix=0.75` | `mcts:200:<ref>,mix=0.5` | 0.173 ± 0.021 | 0.167 ± 0.025 | -2.64 ± 0.94 | 200 (800) | drop |
| `T2x-mix-mix1` | `mcts:200:<ref>,mix=1` | `mcts:200:<ref>,mix=0.5` | 0.136 ± 0.018 | 0.127 ± 0.022 | -5.33 ± 0.98 | 200 (800) | drop |

## Verdict

Drop all of them; mix 0.5 stays. Less playout was much worse (mix 0: utility 0.04–0.05, about −17 centred points, even at equal time). More playout was also worse (0.75: 0.17; 1: 0.14). The net was not yet a usable value function on its own.

## Next

mix 0.5 in every ladder run. Rechecked for 2p core with value_q nets (`c2-mix0-eqtime`, rejected again) in `2026-12-03-wingspan-c2-offline-size-valueq`.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `T2-mix-*`, `T2x-mix-*`. Certain.

