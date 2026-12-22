---
id: 2026-09-09-tzolkin-compute-net-in-arena-cost
title: What a network arm costs in practice — realised batch, µs/eval, CPU per block, training steps/s, self-play games/s (09-09 measurements)
area: tzolkin
kind: analysis
status: done
started: 2026-09-09 10:30
ended: 2026-09-09 23:09
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N9, N11, N12, N14, N19, N22, N27, N30, N33, N39, N61; race .txt footers; see Sources)
related: [2026-09-07-tzolkin-compute-batching-throughput, 2026-09-09-tzolkin-net-warmstart-races, 2026-09-09-tzolkin-net-main-vs-small]
---

## Question
Not a planned experiment: the cost numbers measured as side effects of the 09-09 network races and trainings, collected so the next person can budget a race or a training run without re-measuring. Key question: why does a net arm cost so much more than the 175,000 evals/s self-play figure suggests?

## Setup
- All arena numbers are from `arena`'s own footer (batches, mean size, queue wait, µs per eval inside the net) and `/usr/bin/time -l`, on the pinned `bin2/` (`0fd36d9`) and `bin3/` (`f9789b3`) binaries, with the machine shared with the champion self-play generator (~9-13 of 14 cores) for most of session 2-3.
- Training numbers from `train.py` logs (CPU, `OMP_NUM_THREADS` 3-8).
- No code of its own; see the race records' `code/`.

## Decision rule
none set

## Results
In-arena network serving (realised batch is set by blocks in flight, not by `--batch`):

| run | sims | realised mean batch | µs/eval inside net | other |
|---|---|---|---|---|
| h2-cp (N19) | 2,048 | 8.8 | 85.2 | 1,459 µs queue wait; 6,673 s CPU / 100 blk |
| b2-ft05 (N22) | 2,048 | 8.3 | 107.4 | 1,987 µs queue wait; 7,265 s CPU / 100 blk |
| 8,192 races, conc 28 (N11, N14) | 8,192 | 9-11 | — | 15,000-16,600 evals/s vs 115,000 at batch 256; 0.7-2.0 GB RSS/process |
| smoke-pri (N30) | 512 | 4.6 | 214.5 | 7x the wall of the heuristic-only race |

Cost per block on a saturated machine, ~1 core per arena (N33, N61):

| agent pair | s or CPU-min per block | RSS |
|---|---|---|
| mcts:512 heuristic both sides | 6 s | 122 MB |
| mcts:512 net one side | 44 s | 221 MB |
| mcts:2048 SMALL net one side | ~160-180 s | 304-481 MB |
| mcts:2048 MAIN net one side | 5.1 CPU-min | — |
| mcts:8192 SMALL net one side | ~700 s / 11.3 CPU-min | 651 MB |
| mcts:8192 MAIN net one side | ~47 CPU-min (extrapolated; 0 blocks in 53 CPU-min) | — |

Training throughput: SMALL 6.6-7.2 steps/s idle at batch 1024 x4 (~28,000 rows/s, N9); ~3.2-4 steps/s with the pointer head on a shared machine; MAIN 1.9 steps/s (N39). Self-play `mcts:8192:heuristic:deeper`: 0.68 games/s at 24 in flight on a lightly loaded machine (N12), 0.40 games/s when saturated (coordinator, 09-09 16:27 UTC).

Scheduling (N27): an arena at `nice -n 14` beside the nice-0 generator got 83.5% of one core and 0 blocks in 2 min; run measurements at nice 0.

## Verdict
Inside an arena a net arm runs at batch ~5-11 and ~85-215 µs per evaluation — 5-20x worse per eval than the batched self-play pipeline — because blocks in flight are few and most of a simulation happens outside `evaluate`. Raising `--concurrency` buys batch only sublinearly and costs memory. Budget an 8,192-sim SMALL race at ~11 CPU-min per block, MAIN at ~4x that.

## Next
Use 2,048-sim races for screening (4x cheaper, effects ~2.5x larger per N21), and the offline `valprobe` policy probe (seconds) before any arena. Kill by PID, not `pkill -f` (N14, N33a).

## Sources
- `rs/docs/FINDINGS-net.md` N9, N11, N12, N14, N19, N22, N27, N30, N33, N33a, N39, N61.
- Arena footers in `rs/data.nosync/races/*.txt` (e.g. `smoke-pri.txt` batching line).
- Main transcript `c022ad4d-….jsonl` 09-09 16:21-16:27 UTC for the 0.40 games/s rate.
- Confidence: high for measured rows; the MAIN-at-8,192 figure is an extrapolation stated as such in N61.
