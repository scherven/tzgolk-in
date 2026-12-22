---
id: 2026-09-07-tzolkin-net-runsh-first-loop
title: First end-to-end training loop (run.sh) — heuristic:32 warm start, gen0001 SMALL net, gen0002 self-play
area: tzolkin
kind: pilot
status: abandoned
started: 2026-09-07 09:34
ended: 2026-09-07 10:47
machine: mac
asked_by: user
recorded: reconstructed (rs/data.nosync/log/gen000*, transcript c4bd7590; see Sources)
related: [2026-09-07-tzolkin-compute-batching-throughput, 2026-09-09-tzolkin-net-warmstart-buffer-audit]
---

## Question
Does the whole AlphaZero loop (self-play → train → export → load → self-play with the net) run, and what does a first generation look like? The user asked for "the commands for: a strong run" (13:26 UTC) and then ran `run.sh` themselves.

## Setup
- Code: `rs/run.sh` (commit `944a06a`; first version `812ab88`), `rs/src/bin/selfplay.rs`, `rs/train/train.py`, `rs/train/export.py` (all `944a06a`).
- Step 0, warm start: `selfplay --agent heuristic:32 --games 200000 --out data/replay` (14 games in flight, unbatched).
- Step 1, train: `train.py`, `Arch::SMALL` (1,913,016 params), lr 2e-3, batch 1024 x4 perspective, 3,000 steps, CPU.
- Step 2, self-play: `selfplay --agent mcts3200/data/ckpt/gen0001.safetensors --games 4000`, 512 in flight, batch ≤256, 3 batchers.
- Run twice. The first warm start (13:34 UTC, `gen0000-000-20260907T133433Z`, mean score −17.8, 1,701 games/s) was discarded after the user saw the score head go flat; the agent recentred `z_score` (75/50 → 35/70) and the user restarted. The second run is what is on disk.

## Decision rule
None set. run.sh's built-in check was arena gen N vs gen N−1 each generation.

## Results
- Warm start (second run): **200,000 games, 21,550,717 records, 1 shard, 315 s (634 games/s), mean final score −14.7, 108 records/game, 11.0 GB** (`gen0000-000-20260907T141024Z.tzr`). Policy targets 0.0% usable (heuristic:32 candidates come from an RNG, so every record is `policy_kind = NONE`).
- First run's bug, found from the user's log: `z_score = clip((score−75)/50, −2, 2)` pinned **30.9% of targets at −2.0**, sd 0.208 on the rest, so the score head learned a constant (`score` loss 0.0042 from step 250). Recentred to 35/70: 0% clipped.
- gen0001 train: loss 0.4148 → 0.3200, `rel` 0.1275 → 0.0508 (plateau from ~step 1,000), `rank` 0.2729, 5.0-5.6 steps/s (`results/gen0001-train.log`).
- gen0002 self-play: reached ~300 of 4,000 games in 27 min at 0.12-0.19 games/s, mean score +0.6..+1.1, mean batch 44 → 66, 138,000-154,000 evals/s; ETA reported 5.7-7.4 h (`results/gen0002-selfplay.log`, last line at 10:47 EDT).
- An earlier 150-step net on 3,000 games lost to `heuristic:32` at 64 sims: −8.53 (−12.62, −4.44), win 0.000 (transcript 13:22 UTC). An even earlier "+15.81 STRONGER" claim was the arena ignoring misspelled `--a/--b` flags and running heuristic:32 vs random; the arena now rejects unknown flags.

## Verdict
The pipeline closes end to end on the Rust side and through PyTorch export. The run itself was abandoned: the user switched the project to heuristic/MCTS work at 14:27 UTC (10:27 EDT), and gen0002 never sealed a shard (`data/replay` holds only the gen0000 shard). The warm-start buffer it left behind is what the 09-09 network workstream audited.

## Next
- 2026-09-09-tzolkin-net-warmstart-buffer-audit read this buffer and found it a warm start only (no policy targets, 2 of 8 phases, play 48 points weaker than the champion).
- The agent noted 61% of the 20.5M warm-start records fall outside the 8M `--window`; `WARM_GAMES=80000` would have given the same training set.
- Do not trust an arena verdict without checking the header names the intended candidate.

## Sources
- `rs/data.nosync/log/gen0000-selfplay.log` (1.9 MB, cited not copied), `gen0001-train.log`, `gen0002-selfplay.log` (copied to `results/`).
- Transcript `c4bd7590-6b82-4185-8b9a-4915817d4c60.jsonl`: user messages 13:26, 13:45 (first-run log), 13:54 (restart), 14:13 UTC (second-run log); agent replies 12:49, 13:12, 13:17, 13:47-13:48 UTC.
- Confidence: high for the logged numbers; the stop time of gen0002 is inferred from the log's last line and file mtime (10:47 EDT), the reason from the user's change of direction.
