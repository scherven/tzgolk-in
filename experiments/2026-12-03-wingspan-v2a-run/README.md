---
id: 2026-12-03-wingspan-v2a-run
title: v2a: first full-loop run after the tiers (4 players, all sets, w128b3)
area: wingspan
kind: run
status: stopped
started: 2026-12-03 00:49
ended: 2026-12-03 ~14:00 (after gen 16)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-frozen-bench-data, 2026-12-02-wingspan-n4-search-knobs, 2026-12-03-wingspan-bird-ratings-composite, 2026-12-03-wingspan-v2-core-c2c-run]
---

<!-- wingspan-backfill -->

## Question

With the settings the tiers picked, does the full loop now improve steadily in 4-player all-set games? The user had said they wanted to start the real training around midnight on Dec 3 and said "start the run" (memory, 2026-12-03 00:49). Later checks asked whether it was really improving: "why do you think nothing has beaten gen12? should we stop and look at the results after gen16?" (2026-12-03 12:54 local).

## Setup

- Code: `tools/ladder.py` + `tools/watchdog.sh v2a` after merging the speed branch (`2da44b6`); binaries pinned in `data.nosync/runs/v2a/bin/`.
- Config (`runs/v2a/config.json`): 4p, all sets, w128b3, drop_mode rescale, card_drop 0.7, sims 200, mix 0.5, `net_opts greedy3=0,blas=1,fastdet=1`, steps 3000, 1,500 games/gen, window 10k games, reservoir `d_roll_v1/train` share 0.5→0.1, SPRT gate 0.25 vs 0.29, warm from best, panel on `d_roll_v1/test`, device mps.
- Side checks: `v2a-curve` (gen 12 vs gen 1/gen 6 head-to-head, 50 blocks) and `sets-gen12-no-americas` (gen 12 vs rollout on core+european+oceania, 25 blocks).

## Decision rule

Gate: SPRT p0 0.25 vs p1 0.29 against the best net. No stopping rule set in advance; the user chose to stop after gen 16.

## Results

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-03 01:05 | yes | 0.575 | 7.56 |  |  |
| 2 | 2026-12-03 01:33 | yes | 0.75 | 12.59 |  |  |
| 3 | 2026-12-03 02:02 | no | 0.745 | 13.12 |  |  |
| 4 | 2026-12-03 02:44 | yes | 0.795 | 14.02 |  |  |
| 5 | 2026-12-03 03:22 | no | 0.81 | 14.44 |  |  |
| 6 | 2026-12-03 04:29 | yes | 0.815 | 15.99 |  |  |
| 7 | 2026-12-03 05:23 | no | 0.79 | 14.44 |  |  |
| 8 | 2026-12-03 05:54 | no | 0.705 | 11.91 |  |  |
| 9 | 2026-12-03 06:31 | no | 0.78 | 13.82 |  |  |
| 10 | 2026-12-03 07:38 | yes | 0.84 | 17.01 |  |  |
| 11 | 2026-12-03 08:33 | no | 0.87 | 16.36 |  |  |
| 12 | 2026-12-03 09:41 | yes | 0.785 | 17.65 |  |  |
| 13 | 2026-12-03 10:23 | no | 0.83 | 16.77 |  |  |
| 14 | 2026-12-03 11:07 | no | 0.825 | 16.43 |  |  |
| 15 | 2026-12-03 11:42 | no | 0.79 | 16.63 |  |  |
| 16 | 2026-12-03 13:44 | yes | 0.86 | 17.54 |  |  |

Side checks:

- **`v2a-curve-gen12-vs-gen1`** (logged 2026-12-03 13:39:22): hypothesis: v2a improved between gen 1 and gen 12 (head-to-head, not vs rollout). Flag/setup: `arena 4p all sets 50 blocks, 200 sims`. Baseline: v2a gen1. Metric: gen12 win share (even 0.25). Result: **0.51** ± 0.063. Threshold: none. Decision: **measured**.
- **`v2a-curve-gen12-vs-gen6`** (logged 2026-12-03 13:39:23): hypothesis: v2a improved between gen 6 and gen 12 (head-to-head, not vs rollout). Flag/setup: `arena 4p all sets 50 blocks, 200 sims`. Baseline: v2a gen6. Metric: gen12 win share (even 0.25). Result: **0.355** ± 0.06. Threshold: none. Decision: **measured**.
- **`sets-gen12-no-americas`** (logged 2026-12-03 12:00:20): hypothesis: gen12 (trained only on all-expansion games) keeps its edge over rollout search in core+european+oceania games. Flag/setup: `--sets core+european+oceania`. Baseline: mcts:200:rollout; control gen12 anchor on all sets 0.785+-0.052. Metric: win share vs rollout, 4p 25 blocks. Result: **0.57** ± 0.096. Threshold: none. Decision: **measured**.

Later, in 4-player **core** games vs rollout (100 games, `data.nosync/arena/core4/`): v2a gen 16 0.445 ± 0.087 win share (+3.7 points), against 0.645 ± 0.077 for the 2-player core net c2c gen 14.

## Verdict

v2a improved: gen 12 beat gen 1 at 0.51 win share (even 0.25), and anchor points rose from +7.6 to +17.5. But it was gated and measured only against rollout MCTS, with no outside yardstick for 4 players. Its edge shrank outside its training mix (0.57 vs 0.785), and a 2-player core net beat it at 4-player core. The retrospective calls this "tuned on the wrong game first".

## Next

Stopped after gen 16 (user: "let's stop after 16 and think about new hyperparameters", 2026-12-03 12:00). Bird ratings from gen 12 (`2026-12-03-wingspan-bird-ratings-composite`). v2-ceo (core+european+oceania) and v2-core were set up but never started (user: "set up (but don't start yet)…", 12:03); v2-core was replaced by `2026-12-03-wingspan-v2-core-c2c-run`. Replay and rejected nets deleted 2026-12-04 (`RUNS.md`).

## Sources

- `wingspan/data.nosync/runs/v2a/{config.json,ledger.jsonl}` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`v2a-curve-*`, `sets-gen12-no-americas`).
- `wingspan/RUNS.md`, `wingspan/RETROSPECTIVE.md`; session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-03 12:00–12:54 local); memory `wingspan-training-improvement.md`.

