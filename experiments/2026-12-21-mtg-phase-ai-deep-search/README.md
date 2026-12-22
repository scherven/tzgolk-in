---
id: 2026-12-21-mtg-phase-ai-deep-search
title: Deeper phase search (depth 6, 400 nodes, no time cap) — probe timings and pod A/B
area: mtg
kind: arena
status: stopped
started: 2026-12-20 23:35
ended: 2026-12-21 02:06
machine: mac
asked_by: user
recorded: reconstructed (run folder argmax-ab, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-phase-ai-why-probe, 2026-12-21-mtg-phase-ai-argmax]
---

## Question
The user asked: "what about just like way deeper search? does that just take too long?" Phase's 3-ply search never reaches the opponent's combat. Does a much deeper search fix the wasted casts and win more, and at what cost?

## Setup
- Code: commit cfc7a5d. The phase agent gained `depth/nodes/branch/rollout/samples/budget` options; `budget=0` removes phase's 1.5 s wall-clock cap.
- Probe timings: `code/probe_depths.sh`, `room probe --why` on three Aetherize decisions at:
  - `hard`;
  - `hard:budget=0`;
  - `hard:depth=6:nodes=400:budget=0`;
  - `hard:depth=10:nodes=3000:rollout=4:samples=4:budget=0`.
- Room timings: `code/speed_rooms.sh`, 4 rooms each at default, `budget=0` and depth 6.
- A/B: step ab-deep6 of trainctl job `argmax-ab` (`code/argmax-steps.json`):
  - `phase:hard:play=1:hdraft:depth=6:nodes=400:budget=0*4,phase:hard:play=1:hdraft*4`;
  - planned 200 rooms, seed 5003, binary `mtg6`, 10 threads;
  - stopped by the agent (`STOP now`) after about 98 rooms, at 2026-12-21 02:06.
- Scoring: `code/agentwr.py`.

## Decision rule
None written.

## Results
- Probe: at depth 6, room 6's decision flips to pass (−0.40 vs Aetherize −5.34). Rooms 13 and 3 are in the transcript output, not summarised here.
- Speed:
  - default: 65 s for 4 rooms;
  - `budget=0`: 131 s, about 2×;
  - depth 6: still unfinished after 12 min. A/B rooms took 85–600 s each, about 4.5× slower overall.
- A/B: deep6 vs default **0.494 ±0.035**, 792 games in about 98 rooms. A mid-run read gave 0.484 ±0.036 over 735 games.
- Side finding: phase's 1.5 s cap cuts its searches short under load. So **phase's strength depends on how busy the machine is**, which matters for every A/B with phase in it.

## Verdict
Deeper search made no measurable difference, at about 4.5× the cost (CI ±3.5, so a gain under about 3 points can't be excluded). Not worth pursuing.

## Next
- "Don't pour more time into phase's search settings" (PLAY_NOTHING_REPORT).
- Future phase A/Bs should use `budget=0` or a fixed node count.
- Stopping this job also lost the argmax trace step (see 2026-12-21-mtg-phase-ai-argmax).

## Sources
- `mtg/PLAY_NOTHING_REPORT.md`.
- `mtg/data.nosync/argmax/ab-deep6.{jsonl,log}`; `runs/argmax-ab/STOP`, status "paused" at iteration 3 of 5.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user at 2026-12-21 04:34 UTC;
  - probes 04:35–04:43;
  - A/B reads 06:54 and 07:07 UTC.
- High confidence.
