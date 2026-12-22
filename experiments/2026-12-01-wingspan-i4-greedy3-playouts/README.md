---
id: 2026-12-01-wingspan-i4-greedy3-playouts
title: I4: greedy3 heuristic playouts in rollout search and in net search
area: wingspan
kind: arena
status: done
started: 2026-12-01 13:30
ended: 2026-12-02 16:40
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-heuristic-baselines, 2026-12-01-wingspan-leaf-mix, 2026-12-04-wingspan-c2d-tuck-diagnosis, 2026-12-04-wingspan-rut-origin]
---

<!-- wingspan-backfill -->

## Question

Random playouts average ~50 points, so rollout values come from absurd games. Do greedy3 playouts (a) predict outcomes better, (b) make rollout MCTS stronger, at equal sims and equal time, and (c) still help once the net's value is blended in at `mix` 0.5? (plan item I4; the user said "Then yeah we can run that", 2026-12-01 09:31.)

## Setup

- Calibration: `calib playout` (`src/bin/calib.rs`), 500 positions from greedy3:0.1 games, 64 playouts per policy, 4p all sets, seed 7. Timing: `calib time`, 300 states, single thread.
- Arenas: `tools/queue_i4.sh` (`a4b6b08`) → `tools/arena_exp.py` (`55e2def`), 200 blocks = 800 games, 4p all sets, seed 41; utility = 0.7·win + 0.3·softmax(score/8); even = 0.25.
- Net search: `tools/queue_extra.py` (`ecc5a92`) arenas with the Tier-1 reference net, seed 43, confirmation on seed 1047. N3: the reference net search vs the strongest rollout agent (`queue_night.py`, `f4aae22`).
- Re-timing on the speed build (user: "Yes, re-time it", 2026-12-02 16:35): `data.nosync/experiments/retime/run.sh` (copied to `code/`).
- Commits logged: `ad0a8ea`; `b9395ab`.

## Decision rule

Pre-registered in each entry: keep if utility > 0 by its CI (i.e. above 0.25 even); confirmation rule: "keep iff the first seed keeps and the confirmation's utility mean > 0.25".

## Results

### Calibration (`data.nosync/experiments/i4/playout.txt`)

| policy | utility bias | utility RMSE | corr | score bias | score RMSE | score corr | ms/playout |
|---|---|---|---|---|---|---|---|
| random | −0.0058 | 0.2942 | 0.614 | −9.62 | 13.48 | 0.568 | 0.254 |
| greedy | −0.0092 | 0.3046 | 0.580 | −7.61 | 12.16 | 0.597 | 0.294 |
| greedy2:0.25 | −0.0110 | 0.2937 | 0.616 | −3.36 | 8.24 | 0.715 | 0.513 |
| greedy3 | −0.0117 | 0.2829 | 0.652 | +1.26 | 6.84 | 0.776 | 0.419 |
| greedy3:0.1 | −0.0093 | 0.2847 | 0.646 | +0.04 | 6.76 | 0.773 | 0.417 |

Caveat (logged): realised outcomes are the greedy3:0.1 continuation, so bias is relative to that player. Timing: greedy3 rollout search costs 1.75× per sim (equal time = 113 sims vs 200).

### Rollout search with greedy3 playouts

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `I4-playout-g3-eqsims` | `mcts:200:rollout,greedy3=0` | `mcts:200:rollout` | 0.479 ± 0.028 | 0.51 ± 0.034 | 5.67 ± 0.52 | 200 (800) | keep |
| `I4-playout-g3-eqtime` | `mcts:113:rollout,greedy3=0` | `mcts:200:rollout` | 0.265 ± 0.024 | 0.268 ± 0.029 | 0.08 ± 0.59 | 200 (800) | inconclusive |
| `I4-playout-g3e10-eqsims` | `mcts:200:rollout,greedy3=0.1` | `mcts:200:rollout` | 0.413 ± 0.028 | 0.434 ± 0.034 | 4.11 ± 0.6 | 200 (800) | keep |

### Net search (reference net, mix 0.5) with greedy3 playouts, and vs the strongest rollout agent

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `T2x-playout-mix0.5-greedy3-eqsims` | `mcts:200:<ref>,mix=0.5,greedy3=0` | `mcts:200:<ref>,mix=0.5` | 0.43 ± 0.027 | 0.447 ± 0.032 | 6.71 ± 1.02 | 200 (800) | keep |
| `T2x-playout-mix0.5-greedy3-eqsims-confirm1047` | `mcts:200:<ref>,mix=0.5,greedy3=0` | `mcts:200:<ref>,mix=0.5` | 0.444 ± 0.028 | 0.463 ± 0.034 | 7.49 ± 1.01 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `T2x-playout-mix0.5-greedy3-eqtime` | `mcts:116:<ref>,mix=0.5,greedy3=0` | `mcts:200:<ref>,mix=0.5` | 0.309 ± 0.026 | 0.316 ± 0.03 | 1.25 ± 1.02 | 200 (800) | keep |
| `T2x-playout-mix0.5-greedy3-eqtime-confirm1047` | `mcts:116:<ref>,mix=0.5,greedy3=0` | `mcts:200:<ref>,mix=0.5` | 0.322 ± 0.027 | 0.333 ± 0.032 | 1.22 ± 1.04 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |
| `N3-anchor-ref` | `mcts:200:<ref>,mix=0.5` | `mcts:200:rollout,greedy3=0` | 0.32 ± 0.026 | 0.333 ± 0.031 | 0.5 ± 0.74 | 200 (800) | keep |
| `N3-anchor-ref-confirm1047` | `mcts:200:<ref>,mix=0.5` | `mcts:200:rollout,greedy3=0` | 0.346 ± 0.028 | 0.364 ± 0.034 | 1.33 ± 0.71 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |

Re-timing on the speed build (`retime/time.txt`): with the net at mix 0.5, greedy3 playouts cost only ~10% (equal-time sims 182 vs 200), not 1.75×.

## Verdict

Keep. greedy3 playouts were the biggest single search gain of the pre-run tiers: rollout search +0.48 utility at equal sims, still positive at equal time; inside net search +0.43/+0.44 at equal sims and +0.31/+0.32 at equal time on both seeds. `greedy3=0` went into every later run's `net_opts`. Hindsight: in `2026-12-04-wingspan-c2d-tuck-diagnosis` greedy3 was suspected of the tuck blind spot, but `2026-12-04-wingspan-rut-origin` showed the habits predate it.

## Next

Default in v2a, c2*, c3*, c4a (`net_opts greedy3=0`). The weakened variant `xp=0.3` was tried in c3a (`2026-12-04-wingspan-c3a-xp-playout-run`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `I4-T0-playout-calibration`, `I4-playout-*`, `T2x-playout-*`, `N3-anchor-ref*`. Certain.
- `wingspan/data.nosync/experiments/{i4,retime,tier2x,night}/`; session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-01 09:31, 2026-12-02 16:35).

