---
id: 2026-12-16-mtg-dryrun-pair-draft
title: Dry run of shared (Mac + PC) draft collection before pair training
area: mtg
kind: pilot
status: done
started: 2026-12-16 22:01
ended: 2026-12-16 22:02
machine: mac
asked_by: user
recorded: reconstructed (run folder and session transcript)
related: [2026-12-16-mtg-bench-speed, 2026-12-16-mtg-fdn-draft-1]
---

## Question
Does a draft PPO run work end to end with the PC as a collect helper ("pair training = training on mac and windows simultaneously", user 12-16 20:49) before the midnight start?

## Setup
- Code: `selfplay/train/ppo.py` with `selfplay/train/shared_collect.py` (trainctl helpers), main at about bc0f838.
- Run: `mtg/data.nosync/runs/dryrun-pair-draft`, 4 iterations × 1,000 drafts, 8 players, 14 threads, MPS, seed 1, fresh net (no init). Config `results/run-config.json`, log `results/ppo.out`.

## Decision rule
none set (must finish cleanly with parity intact).

## Results
- Iteration 1: the PC was asked for 500 games and failed at once (`{"error": "no action collect"}`: the PC's trainctl server was on pre-sync code); the Mac played the missing 500 itself as designed.
- The user then asked not to load the PC ("wait don't load the pc, it has other work on it now", 22:01). Iterations 2–4 ran on the Mac only.
- 4/4 iterations, ~18 s each (collect ~8 s, update ~9 s), parity 7.2e-7.

## Verdict
The draft pipeline and the helper fallback work; the PC side was not tested (old server code). Pairing was judged to barely help draft (update-bound), so the overnight plan became draft on the Mac and play on the PC, each alone.

## Next
`2026-12-16-mtg-fdn-draft-1` (Mac) and `2026-12-16-mtg-fdn-play-night1` (PC).

## Sources
- `mtg/data.nosync/runs/dryrun-pair-draft/` (config, ppo.out, log.jsonl, eval/).
- Transcript `4a81ad7f-…jsonl`, assistant 2026-12-16 22:02–22:07 local.
- Confidence: high.
