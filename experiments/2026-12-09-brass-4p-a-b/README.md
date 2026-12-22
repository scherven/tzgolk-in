---
id: 2026-12-09-brass-4p-a-b
title: First 4p PPO runs, 4p-a (from scratch) and 4p-b (from 2p pilot-b)
area: brass
kind: run
status: done
started: 2026-12-09 11:22
ended: 2026-12-10 09:35
machine: mac
asked_by: user
recorded: reconstructed (run folders, LEAGUE.md, transcript d34fba56)
related: [2026-12-09-brass-pilot-critic-ab, 2026-12-09-brass-existing-net-tests, 2026-12-09-brass-brasszero-bridge]
---

## Question
Train 4-player Brass nets: does starting from the 2p net help, and how strong do they get? The user: "after this search, let's look at lessons learned, and then start 4p."

## Setup
- Code: `afe7876`, campaign `brass/ai/campaigns/fourp.json` (`fd05ddc`).
- Command: `--players 4 --games 1000 --threads 6 --residual --eval-every 25 --eval-deals 200`; `4p-a` from scratch, `4p-b` with `--init pilot-b/state.pt`. Service `brass-4p`, deadline 07:52 Dec 10.
- Scale: 4p-a reached i2726, 4p-b i2603 (both stopped 2026-12-10, the Mac paused 05:35–09:35 and the runs stopped at their deadline on resume). ~10–25 s/iteration.

## Decision rule
None set.

## Results
- Self-play mean score at the end: 4p-a 131.5, 4p-b 129.9.
- Untrained 2p net already beat 3 greedy by +63 VP in 4p, so greedy saturated immediately.
- Cross-play (i780-ish nets, argmax, 200 deals): 1 × 4p-a vs 3 × 4p-b −10.0 ± 0.8; 1 × 4p-b vs 3 × 4p-a +1.7 ± 0.9.
- Habits (`results/4p-a.jsonl`, `results/4p-b.jsonl`): 4p-b inherited pilot-b's round-1 scout (100% at i0, drifting to ~55% sampled); 4p-a never scouts in round 1; Pottery III ~0 in both; cotton 4p-a ~1.0 → 0.16 per player-game.
- vs BrassZero: +49 to +74 VP throughout ([2026-12-09-brass-brasszero-bridge]).
- Eval curves: `results/eval_summary.txt`.

## Verdict
4p-b (warm start) is the stronger net and became the base for nearly every later branch (`brass/data.nosync/inits/4p-b-i2603.*`, also i780 and i2392). 4p-a became a "different style" foil and league opponent (`inits/league/4p-a-i2720`).

## Next
Local-maximum probes on 4p-b ([2026-12-09-brass-local-max-probes]), 4p-lead, exploiters, styles, league, 4p-cont.

## Sources
`brass/data.nosync/runs/4p-a`, `4p-b` (config, status, log, eval), `brass-4p.log`, `brass/data.nosync/habits/`; `selfplay/LEAGUE.md` "Evidence from existing runs"; transcript d34fba56 (16:23Z Dec 9 launch, 14:37Z Dec 10 status). High confidence.
