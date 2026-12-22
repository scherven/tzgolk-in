---
id: 2026-09-09-tzolkin-net-main-vs-small
title: Arch::MAIN (4.3M) vs SMALL (1.9M) on 724k champion records — offline, m2-main at 2,048, m8-main and d2-cap abandoned
area: tzolkin
kind: arena
status: done
started: 2026-09-09 17:34
ended: 2026-09-09 23:07
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N35, N39, N42, N45(d), N49, N50b-d, N53c, N61; race files; transcripts; see Sources)
related: [2026-09-09-tzolkin-net-holdout-misaim, 2026-09-09-tzolkin-net-full-buffer-retrain, 2026-09-09-tzolkin-compute-net-in-arena-cost]
---

## Question
N35 found SMALL's value head getting worse as policy training improved (0.2659 → 0.2686 → 0.2771 → 0.2812 rmse; prediction sd 0.224 → 0.195 vs target 0.361) and read it as a capacity squeeze. Does 2.3x the parameters (Arch::MAIN) relieve it and convert into arena strength? The session-3 brief then asked for "`m8-main` — `Arch::MAIN` at 8,192 … If it is still too expensive, say so with the number".

## Setup
- `m3000`/`m8000`: `Arch::MAIN`, 4,332,376 params, same `champ-frozen` data and recipe (lr 2e-3, batch 1024 x4, `--holdout 0.05`), 8,000 steps at 1.9 steps/s (~70 min); `rs/data.nosync/net/ckpt/m{3000,8000}`. Command in `code/train_main_and_races.sh`.
- `m2-main`: `mcts:2048:m8000@0.5:cp=0.06,pri=eval` vs `mcts:2048:heuristic:cp=0.06`, conc 6 — same race as `f2-full` with only the checkpoint changed.
- `m8-main`: same at 8,192/deeper, seed 15000000, conc 6 (started twice; abandoned).
- `d2-cap`: m8000@0.5 vs p2000@0.5 head to head at 2,048, seed 16000000 — stopped at 0 blocks.

## Decision rule
None preset; reads against f2-full (SMALL p2000) +14.25 [+12.35, +16.15].

## Results
Offline as first measured (N39, N42; probe = gen0020-003 tail): MAIN value sd 0.259/0.241, slope 0.91/0.98; policy CE ALL 0.8288 vs SMALL 0.8768, top-1 0.693 vs 0.661; MAIN@0.5 rmse 0.2593. **These were training-set numbers** — on honest holdouts MAIN's policy edge is 0.001-0.004 nats and its value is no better (N53c; see 2026-09-09-tzolkin-net-holdout-misaim).

`m2-main` (`results/m2-main.*`):

| blocks | centred (95% CI) |
|---|---|
| 6 | +17.23 (+15.16, +19.30) — N49's "+3.0 over SMALL" |
| 12 | +15.31 (+12.89, +17.73) |
| 23 | +15.36 (+13.47, +17.25) |
| **38** | **+14.87 (+13.55, +16.19)**, win 0.839, 152 games |

Gap to SMALL: **+0.62**, intervals overlapping almost entirely.

`m8-main`: **0 blocks** after 52:55 CPU / 41:32 wall; extrapolated ~47 CPU-min/block, ~4.7 CPU-h for a first burst of 6 blocks (4.2x SMALL's cost per block at 8,192). Stopped (N61).

## Verdict
At 724k records MAIN is not worth anything in the arena: N49's +3.0 at 6 blocks was noise and N45(d)'s "what binds now is parameters" rested on a memorised probe set. N64 later explained it: MAIN at 724k records was data-bound (it memorised), not capacity-relieved. SMALL p2000 stays the champion's net.

## Next
Full-buffer retrain (2026-09-09-tzolkin-net-full-buffer-retrain) answered the data-vs-capacity question properly. Do not quote N42/N45(d)/N49 without N50b-d and N53. Don't race MAIN at 8,192 on one shared core (~4.3 h wall per reading).

## Sources
- `rs/docs/FINDINGS-net.md` N35, N39, N42, N45, N49, N50, N50c, N50d, N53c, N57, N61 (commits `2105d81`, `e913eb8`).
- `rs/data.nosync/races/{m2-main,m8-main,d2-cap}.{jsonl,txt}` copied (m8-main and d2-cap JSONL empty).
- `c022ad4d-…/subagents/agent-a0720a46bfcccd2f2.jsonl` and `agent-a50a9de5bbb658e7e.jsonl`; coordinator correction to the user 09-10 03:12 UTC.
