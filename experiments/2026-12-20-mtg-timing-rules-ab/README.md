---
id: 2026-12-20-mtg-timing-rules-ab
title: Timing and no-effect rules over the heuristic, phase and the play net (timing-ab, net-timing)
area: mtg
kind: test
status: done
started: 2026-12-20 23:18
ended: 2026-12-21 03:30
machine: mac
asked_by: user
recorded: reconstructed (job folders, step configs, PLAY_NOTHING_REPORT.md)
related: [2026-12-21-mtg-bridge-final-eval]
---

## Question
Do text timing rules (flash on the opponent's turn, Aetherize only against attackers, Time Stop only in response) and the "no-effect" check (strike a cast that changes nothing) make the heuristic, phase's AI or our play net stronger? The user saw phase cast Aetherize in its own upkeep and asked "Add timing rule" (12-20 23:14), then asked why it happens at all (23:22).

## Setup
- Code: timing rules 5b512c7; `net:…+timing/+noeffect` agent suffixes ffada65; `mtg/tools/lab_job.py` (9941d19). Step files in `code/timing-steps.json` and `code/net-timing-steps.json`; `code/agentwr.py` (uncommitted) counts per-agent win rates in room logs.
- `timing-ab` (23:18–00:04): rooms of 4 rule seats + 4 plain seats, FDN, heuristic drafts. `ab-heur`: `heuristic:timing*4,heuristic*4`, 3,000 rooms; `ab-phase`: `phase:hard:play=1:hdraft:timing*4` vs plain, 600 rooms. Binary `heur-lab/bin/mtg4`.
- `net-timing` (03:08–03:30): net c01 (`bridge/nets/play-accepted-c01`) `+noeffect` and `+timing` vs plain c01, 1,500 rooms each, `heur-lab/bin/mtg8`.
- Data in `mtg/data.nosync/timing/` and `mtg/data.nosync/net-timing/`.

## Decision rule
none set.

## Results
(from `mtg/PLAY_NOTHING_REPORT.md`)

| arm vs plain | result |
|---|---|
| heuristic + timing | 0.508 ±0.006 (~24k games) |
| phase:hard + timing | 0.495 ±0.016 (3,826 games) |
| net c01 + timing | 0.499 ±0.010 |
| net c01 + noeffect | 0.497 ±0.009 |

(phase + noeffect, 0.515 ±0.017, and heuristic + noeffect, 0.505, came from the other jobs of that night.)

## Verdict
The timing rules give the heuristic a small real gain, nothing to phase, and nothing to the net. The net already wastes few instant casts (2.6% vs phase's 9.6%).

## Next
`noeffect` was added to phase's baseline arm (the bridge final eval ran `phase:hard:noeffect`). The full night is in the play-nothing report, which another record covers.

## Sources
- `mtg/data.nosync/runs/{timing-ab,net-timing}/` (config, log.jsonl), `mtg/data.nosync/{timing,net-timing}/` (steps, logs, room jsonl).
- `mtg/PLAY_NOTHING_REPORT.md` ("What I measured").
- Transcript `4a81ad7f-…jsonl` user 12-20 23:14 and 23:22 local.
- Confidence: medium. Win rates are from the report and were not recomputed from the room logs here; the exact mapping of report rows to these two jobs is inferred from agent names and game counts.
