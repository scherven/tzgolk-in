---
id: 2026-12-01-wingspan-heuristic-baselines
title: Heuristic bots greedy / greedy2 / greedy3: score tables and the greedy2 stall
area: wingspan
kind: arena
status: done
started: 2026-12-01 09:17
ended: 2026-12-01 09:35
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-i4-greedy3-playouts]
---

<!-- wingspan-backfill -->

## Question

How many points do simple heuristic players score, and which is the best candidate for heuristic playouts (plan item I4)? The user asked "what is the average score of just the heuristics?" (2026-12-01 07:50 local), then, about pure greedy2 scoring below its ε-noisy version: "Confirm how it gets stuck. Then yeah we can run that" (09:31).

## Setup

- Code: `src/agent.rs` heuristics (`greedy`, `greedy2` food-aware, `greedy3` = greedy2 with the egg-cost stall fixed; `:p` = ε-random with probability p); `src/bin/arena.rs`; `src/bin/heurdiag.rs` for the stall. Commits `733a790`; `91e665b`; `ef199d1`.
- 4 players, all sets, seed 11, 1,000 blocks (4,000 games) per table. One candidate seat vs three baseline seats, or a self-table.
- Stall diagnosis: `heurdiag --agent greedy2`, 2,000 games.

## Decision rule

none set (measurements).

## Results

| entry | table | candidate mean pts ± 95% | table mean | win share ± 95% | games |
|---|---|---|---|---|---|
| `T0-heur-greedy-vs-greedy` | Self-table: every seat plays greedy | 53.91 ± 0.39 | 54.03 | 0.25 ± 0.013 | 4000 |
| `T0-heur-greedy-vs-greedy:0.25` | greedy in one seat, greedy:0.25 in the other three | 53.68 ± 0.4 | 55.91 | 0.207 ± 0.012 | 4000 |
| `T0-heur-greedy-vs-random` | greedy in one seat, random in the other three | 54.65 ± 0.4 | 51.27 | 0.402 ± 0.016 | 4000 |
| `T0-heur-greedy:0.25-vs-greedy:0.25` | Self-table: every seat plays greedy:0.25 | 56.62 ± 0.35 | 56.53 | 0.252 ± 0.013 | 4000 |
| `T0-heur-greedy:0.25-vs-random` | greedy:0.25 in one seat, random in the other three | 57.59 ± 0.34 | 51.95 | 0.476 ± 0.015 | 4000 |
| `T0-heur-random-vs-random` | Self-table: every seat plays random | 49.89 ± 0.3 | 49.98 | 0.242 ± 0.013 | 4000 |
| `T0-heur-greedy:0.1-vs-greedy:0.1` | Self-table: every seat plays greedy:0.1 | 55.42 ± 0.38 | 55.6 | 0.245 ± 0.013 | 4000 |
| `T0-heur-greedy:0.1-vs-random` | greedy:0.1 in one seat, random in the other three | 56.47 ± 0.37 | 51.71 | 0.46 ± 0.015 | 4000 |
| `T0-heur-greedy:0.5-vs-greedy:0.5` | Self-table: every seat plays greedy:0.5 | 56.16 ± 0.31 | 56.36 | 0.248 ± 0.013 | 4000 |
| `T0-heur-greedy:0.5-vs-random` | greedy:0.5 in one seat, random in the other three | 57.18 ± 0.32 | 51.75 | 0.46 ± 0.016 | 4000 |
| `T0-heur-greedy:0.75-vs-greedy:0.75` | Self-table: every seat plays greedy:0.75 | 54 ± 0.31 | 54.25 | 0.234 ± 0.013 | 4000 |
| `T0-heur-greedy:0.75-vs-random` | greedy:0.75 in one seat, random in the other three | 54.99 ± 0.32 | 51.13 | 0.391 ± 0.015 | 4000 |
| `T0-heur-greedy2-vs-greedy2` | Self-table: every seat plays greedy2 | 62.09 ± 0.49 | 61.94 | 0.256 ± 0.013 | 4000 |
| `T0-heur-greedy2-vs-random` | greedy2 in one seat, random in the other three | 63.2 ± 0.5 | 53.61 | 0.603 ± 0.016 | 4000 |
| `T0-heur-greedy2:0.1-vs-greedy2:0.1` | Self-table: every seat plays greedy2:0.1 | 64.47 ± 0.45 | 64.43 | 0.248 ± 0.014 | 4000 |
| `T0-heur-greedy2:0.1-vs-greedy:0.25` | greedy2:0.1 in one seat, greedy:0.25 in the other three | 64.56 ± 0.45 | 58.48 | 0.499 ± 0.015 | 4000 |
| `T0-heur-greedy2:0.1-vs-random` | greedy2:0.1 in one seat, random in the other three | 65.79 ± 0.45 | 54.06 | 0.686 ± 0.015 | 4000 |
| `T0-heur-greedy2:0.25-vs-greedy2:0.25` | Self-table: every seat plays greedy2:0.25 | 65.1 ± 0.39 | 65 | 0.251 ± 0.013 | 4000 |
| `T0-heur-greedy2:0.25-vs-random` | greedy2:0.25 in one seat, random in the other three | 66.56 ± 0.4 | 54.04 | 0.726 ± 0.014 | 4000 |
| `T0-heur-greedy2:0.5-vs-greedy2:0.5` | Self-table: every seat plays greedy2:0.5 | 61.87 ± 0.33 | 62.09 | 0.245 ± 0.013 | 4000 |
| `T0-heur-greedy2:0.5-vs-random` | greedy2:0.5 in one seat, random in the other three | 63.64 ± 0.35 | 53.22 | 0.661 ± 0.015 | 4000 |
| `T0-heur-greedy3-vs-greedy2:0.25` | greedy3 in one seat, greedy2:0.25 in the other three | 74.57 ± 0.32 | 67.22 | 0.493 ± 0.015 | 4000 |
| `T0-heur-greedy3-vs-greedy3` | Self-table: every seat plays greedy3 | 73.44 ± 0.32 | 73.5 | 0.249 ± 0.013 | 4000 |
| `T0-heur-greedy3-vs-random` | greedy3 in one seat, random in the other three | 75.51 ± 0.33 | 56.26 | 0.918 ± 0.008 | 4000 |
| `T0-heur-greedy3:0.1-vs-greedy2:0.25` | greedy3:0.1 in one seat, greedy2:0.25 in the other three | 71.92 ± 0.34 | 66.43 | 0.415 ± 0.015 | 4000 |
| `T0-heur-greedy3:0.1-vs-greedy3:0.1` | Self-table: every seat plays greedy3:0.1 | 71.37 ± 0.32 | 71.31 | 0.247 ± 0.013 | 4000 |
| `T0-heur-greedy3:0.1-vs-random` | greedy3:0.1 in one seat, random in the other three | 73.03 ± 0.34 | 55.51 | 0.875 ± 0.01 | 4000 |
| `T0-heur-greedy3:0.25-vs-greedy3:0.25` | Self-table: every seat plays greedy3:0.25 | 68 ± 0.33 | 68.01 | 0.248 ± 0.013 | 4000 |
| `T0-heur-greedy3:0.25-vs-random` | greedy3:0.25 in one seat, random in the other three | 69.9 ± 0.33 | 54.84 | 0.819 ± 0.012 | 4000 |

Stall diagnosis:

- **`T0-diag-greedy2-stall`** (logged 2026-12-01 09:34:52): hypothesis: Pure greedy2 underperforms greedy2 with randomness because it stalls. Flag/setup: `heurdiag --agent greedy2`. Baseline: —. Metric: share of turns gaining food for a bird it can pay for but lacks the eggs to place. Result: **25.0**, n 2000. Threshold: none. Decision: **confirmed; fixed in greedy3 (1.2% of turns)**. Note: pure greedy2 ended games with 11.1 unused food per player; greedy3 2.8

## Verdict

greedy < greedy2 < greedy3. Pure greedy2 stalled: 25% of its turns gained food for a bird it could pay for but had no eggs to place. greedy3 fixed that (1.2% of turns) and scores ~73 points in a self-table vs random's ~50. greedy3 became the heuristic for playout tests. The user agreed with food-aware biasing ("food-aware seems fine…", 08:24).

## Next

greedy3 playouts tested in `2026-12-01-wingspan-i4-greedy3-playouts`.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): entries `T0-heur-*`, `T0-diag-greedy2-stall`. Certain.
- session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (user messages 2026-12-01 07:50, 08:24, 09:31 local).

