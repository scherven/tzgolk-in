---
id: 2026-12-16-infra-machine-bench
title: Machine benchmark — how fast would training run on the Mac and on the PC (bench.py, quick and --real)
area: infra
kind: test
status: done
started: 2026-12-16 15:57
ended: 2026-12-16 22:06
machine: both
asked_by: user
recorded: reconstructed (bench JSON files, commit messages 8b2c012 and 668fc5a, session transcript 4a81ad7f 2026-12-16/17)
related: [2026-12-16-mtg-bench-speed, 2026-12-16-infra-update-speed-mps, 2026-12-16-infra-build-profile-iter, 2026-12-16-infra-multi-machine-switch-test]
---

## Question
How many PPO iterations per hour would each computer give per MTG layer (draft, build, play), and is collection or the update the bottleneck? The answers decided which computer trains which run, and whether a GPU helps.
- The user, 2026-12-16: benchmark both computers "on a real run (not a toy network)" before training; "Try to speed up benchmarking as much as possible".
- The PC's numbers came back from the PC's session before the first overnight runs: "the pc number are 184/1220/play unmeasured" (user, 12-16 22:06 local).

This record is the machine-level comparison and the benchmark's own validity. The per-layer MTG speed-up A/Bs from that evening are in `2026-12-16-mtg-bench-speed`.

## Setup
- Code: `mtg/tools/bench.py` (commit `8b2c012`).
  - Quick mode: synthetic collection at 1 and all threads plus records/s of forward+backward per torch device, extrapolated to iterations/hour.
  - `--real`: actual `ppo.py` iterations per layer, 1,000 games, the training net shape (256×6), release binaries, writes `<host>-real.json`.
- Benchmark speed-ups (commit `668fc5a`):
  - `PPO_BENCH_MINIBATCHES=N` times N minibatches and scales the time to the whole update, validated against a full update;
  - 2 iterations with no discarded warm-up;
  - `--layers` merges into the earlier result file.
- Mac: M4 Pro, 14 threads (10P+4E), 24 GB RAM, torch 2.5.0 at the time; quiet machine for the real run, engine agents paused.
- PC: Windows, 16 threads, CUDA GPU (model not recorded here); run by the PC's own Claude session following `mtg/WINDOWS_SETUP.md`.
- Result files: `mtg/data.nosync/bench/Mac.json`, `Mac-real.json` (copies in `2026-12-16-mtg-bench-speed/results/`). The PC's JSON stays on the PC and is not on the Mac.

## Decision rule
None set. The numbers were used to plan the overnight runs (which computer owns which layer, and a `--stop-at` for 8 hours).

## Results
**Mac quick mode** (15:57, FDN fixer compiling, so a lower bound):

| Layer | Collect, all threads | Update | Est. iterations/h |
|---|---|---|---|
| draft | 3.9 games/s | — | 26 |
| build | 6.3 games/s | — | 53 |
| play | 4.5 games/s | — | 35 |

Training records/s: CPU 15,324, MPS 7,126. On torch 2.5 the CPU was 2× faster than the Apple GPU.

The quick mode badly underestimated collection; real iterations play many games per thread at once.

**Mac `--real`** (quiet, 18:27–19:40):

| Layer | Collect | Update | Iterations/h |
|---|---|---|---|
| draft | 7.9 s (148 games/s) | 68.2 s | 47 |
| build | 2.6 s (728 games/s) | 3.4 s | 600 |
| play | 41.8 s | 11.3 s | 68 → **invalid**; 54 after the fix |

- The first play run hung for 25+ minutes. About 0.5% of games become runaway boards (600–3,700 objects), and one game held a core for 20 minutes.
- The fix capped games at 600 objects or 30 s. That 30 s cap was then found to count wall time since game start, while each thread interleaves 64 games, so it cut **69% of play games** as draws and made "68 it/h" wrong.
- With the cap moved to engine time per game (5 s), play measured 54 it/h under load (commit `a625e09`).

**Benchmark method checks:**
- Scaled update from 20 of about 220 minibatches: 89.1 s against 89.7 s timed in full.
- The first iteration is no slower than later ones, so the warm-up was dropped.
- `--real` went from about 8 to about 3.5 minutes.

**After the same evening's speed-ups** (Mac, MPS, 14 threads × 128 lanes): draft about 210 it/h, play about 79 it/h (`2026-12-16-mtg-bench-speed`, `2026-12-16-infra-update-speed-mps`).

**PC** (`--real`, reported by the user): draft **184** it/h, build **1,220** it/h, play not measured. Later play throughput on the PC was about 39 games/s against about 20 on the Mac (`mtg/research/bridge2/06-compute.md`, 2026-12-21).

## Verdict
- Draft is update-bound (GPU matters); play is collect-bound (cores and engine speed matter).
- The PC builds faster (1,220 vs 600 it/h) and later played about 2× faster. The Mac's GPU makes it the better draft trainer after the MPS fix.
- The quick mode is only a rough first look; use `--real`.
- The play numbers before 19:40 on 12-16 are invalid (the wall-clock cap bug).

## Next
- Overnight split: draft on the Mac, play on the PC (`2026-12-16-mtg-fdn-draft-1`, `2026-12-16-mtg-fdn-play-night1`).
- The dashboard's computers table shows each machine's benchmark next to the live run speed (`3dff8dc`, `a096631`).
- When benchmarking a new machine, use `bench.py --real` on release binaries, or `--profile iter` for a first look; never with game caps off.

## Sources
- `mtg/data.nosync/bench/Mac.json`, `Mac-real.json` (certain; Mac-real carries the invalid-68 note).
- Commit messages `8b2c012`, `668fc5a`, `a625e09`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-16 20:57–2026-12-17 03:06 UTC: quick-mode report, the real-run report, the cap bug at 00:40 UTC, and the user's PC numbers at 03:06 UTC (certain).
- PC details (GPU model, JSON) were not recoverable from the Mac.
- Times are local (UTC−5).
