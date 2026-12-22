---
id: 2026-12-16-mtg-bench-speed
title: MTG training speed benchmark and speed-up A/Bs on the Mac
area: mtg
kind: test
status: done
started: 2026-12-16 15:57
ended: 2026-12-16 22:00
machine: mac
asked_by: user
recorded: reconstructed (bench JSON files and session transcript; see Sources)
related: [2026-12-16-mtg-dryrun-pair-draft]
---

## Question
How fast can each MTG layer (draft, build, play) train per computer, and which speed-ups and settings are worth keeping before the first overnight runs? The user: "Can we have a script to profile a computer and see how fast training would be on it?" (12-16 15:54), "Try to speed up benchmarking as much as possible" (18:41), "alright run all the speedups and a/b tests to find the best, we start pair training at midnight" (20:48).

## Setup
- Code: `mtg/tools/bench.py` (first 8b2c012, `--real` and GPU device pick b1d640b); A/B mode writes `bench/Mac-ab-*.json`. Torch upgraded 2.5 → 2.15 so the MPS GPU works (b1d640b).
- Runs: `bench.py` (synthetic, 15:57), `bench.py --real` (2 real ppo.py iterations of 1,000 games per layer, 19:38), A/Bs at 21:01 (devgather vs hostgather) and 22:00 (threads 12/14/16, lanes 128).
- Results: `results/Mac.json`, `results/Mac-real.json`, `results/Mac-ab-20261216-210137.json`, `results/Mac-ab-20261216-220036.json`.

## Decision rule
none set (pick the fastest variant that keeps Rust/PyTorch parity).

## Results
- `--real`, Mac, quiet (19:38): draft 47 it/h (collect 7.9 s, update 68.2 s), build 600 it/h, play 54 it/h after a bug fix (the first "68 it/h" was invalid: a wall-clock per-game cap ended 69% of play games as draws).
- After the card-feature sum rewrite (99a1269) and MPS: draft update 68 s → ~9 s; draft ~210 it/h on the Mac.
- A/B 21:01 (play/draft, MPS): hostgather −15.6% on draft, +5.3% on play (kept device gather).
- A/B 22:00: play t12 76.5 it/h, t14 66.7, **t14 + 128 lanes 79.3**, t16 77.0; draft t14l128 209.9 it/h (best). 128 lanes per thread became the default (+19% play, +3% draft).
- Profile of play: hidden-info view copy 36%, phase legal-move generation 37%, phase apply 31%, net 1.4%.

## Verdict
Draft training was update-bound and the fix (matrix-product card sum + GPU) made it ~4–7× faster. Play is collect-bound (engine time). Runaway games (0.5–1.5%) needed object and engine-time caps (5 s engine time, 600 objects). These numbers set the overnight run plans.

## Next
Overnight runs `2026-12-16-mtg-fdn-draft-1` (Mac) and `2026-12-16-mtg-fdn-play-night1` (PC). Phase engine speed work went to the refusal-pattern agent.

## Sources
- `mtg/data.nosync/bench/*.json` (copied to `results/`).
- Transcript `4a81ad7f-…jsonl`, assistant reports 2026-12-16 18:28, 18:56, 19:40, 20:28, 20:45 and 22:02 local.
- Confidence: high for A/B numbers (files); the per-change speed-ups are from the transcript.
