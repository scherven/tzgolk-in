---
id: 2026-12-02-wingspan-n4-search-knobs
title: Night N4: search knobs at equal sims on the chosen search (speed, c, FPU, sims, tuned Gumbel, qnorm)
area: wingspan
kind: arena
status: done
started: 2026-12-02 ~16:35
ended: 2026-12-02 20:19
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-search-options, 2026-12-03-wingspan-v2a-run]
---

<!-- wingspan-backfill -->

## Question

On top of the search chosen so far (mix 0.5, greedy3 playouts, reuse), does any knob help: the speed build, PUCT c, first-play urgency, 100/400 sims, tuned Gumbel, qnorm with high c? Part of the user's night request for hyperparameters before the real run.

## Setup

- `queue_night.py` (N4 runs with reuse=1 in both seats, `b9395ab`), candidate `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,…` vs the same base; 200 blocks, 4p all sets. Logged commits `b9395ab`.

## Decision rule

Keep if utility > 0.25 by CI; confirm on seed 1047.

## Results

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `N4-search-speed` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,blas=1,fastdet=1` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.259 ± 0.025 | 0.258 ± 0.029 | 0.32 ± 1.24 | 200 (800) | inconclusive |
| `N4-search-c2` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,c=2` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.193 ± 0.023 | 0.195 ± 0.026 | -5.82 ± 1.3 | 200 (800) | drop |
| `N4-search-c0.5` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,c=0.5` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.264 ± 0.023 | 0.258 ± 0.027 | 2.79 ± 1.09 | 200 (800) | inconclusive |
| `N4-search-fpu0` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,fpu=0` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.261 ± 0.026 | 0.265 ± 0.031 | -0.2 ± 1.13 | 200 (800) | inconclusive |
| `N4-search-fpu0.2` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,fpu=0.2` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.248 ± 0.023 | 0.251 ± 0.028 | -0.63 ± 1.15 | 200 (800) | inconclusive |
| `N4-search-sims100` | `mcts:100:<ref>,mix=0.5,greedy3=0,reuse=1` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.13 ± 0.019 | 0.124 ± 0.022 | -7.36 ± 1.17 | 200 (800) | drop |
| `N4-search-sims400` | `mcts:400:<ref>,mix=0.5,greedy3=0,reuse=1` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.381 ± 0.026 | 0.392 ± 0.03 | 6.56 ± 1.08 | 200 (800) | keep |
| `N4-search-sims400-confirm1047` | `mcts:400:<ref>,mix=0.5,greedy3=0,reuse=1` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.363 ± 0.029 | 0.371 ± 0.034 | 6.17 ± 1.11 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `N4-search-gumbel16-tuned` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,gumbel=16,cscale=0.1,gnoise=0` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.23 ± 0.021 | 0.232 ± 0.025 | -1.94 ± 1.08 | 200 (800) | inconclusive |
| `N4-search-gumbel4-tuned` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,gumbel=4,cscale=0.1,gnoise=0` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.2 ± 0.022 | 0.195 ± 0.026 | -2.83 ± 1.2 | 200 (800) | drop |
| `N4-search-qnorm-c25` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,qnorm=1,c=25` | `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1` | 0.18 ± 0.021 | 0.166 ± 0.025 | 1.83 ± 0.88 | 200 (800) | drop |

## Verdict

Only 400 sims kept (0.38/0.36 on two seeds): more search is worth a lot. 100 sims was much worse (0.13). Every other knob was inconclusive or worse. Speed build: no change in play (0.259, inconclusive), as intended.

## Next

v2a started at 200 sims; 400 sims vs more games was left as an open question for the user (memory note, 2026-12-03). c2b tested sims=400 in a live run (`2026-12-03-wingspan-c2-ladder-runs`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `N4-search-*`. Certain.

