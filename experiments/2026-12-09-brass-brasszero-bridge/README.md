---
id: 2026-12-09-brass-brasszero-bridge
title: BrassZero bridge (lockstep rules check) and the periodic xbench benchmark
area: brass
kind: arena
status: done
started: 2026-12-09 09:46
ended: 2026-12-10 09:38
machine: mac
asked_by: user
recorded: reconstructed (xbench data, memory file brass-engine.md, TRAINING_LESSONS.md, transcript d34fba56)
related: [2026-12-09-brass-4p-a-b, 2026-12-09-brass-4p-lead]
---

## Question
Is our self-play strength real, or only "incestuous" self-play? The user asked "can we pull any of the other projects to test against?", chose "BrassZero at 4p", then: "Let's run that now, and periodically so we can verify self-play isn't incestuous."

## Setup
- Code (ours): `3148033` `brass/tools/xbridge/bridge.py`, `brass/tools/xbridge/xbench.py`, `brass/ai/src/bin/brass-xserve.rs`. Bridge fix for era-end shortfall matching made during the session (later commits to the same files).
- Third party: BrassZero (script-amv/brasszero, Apache-2.0), checkout and checkpoints 788/843 in `brass/external.nosync/` (git-ignored). Not copied here; cited by path only.
- Method: our engine referees; BrassZero runs its own engine in lockstep and moves are translated by matching their effect, so every move doubles as a rules check.
- Calibration: BrassZero #788 vs 3 greedy in their engine and through the bridge (`code/session_commands.sh`).
- xbench service `brass-xbench`: every 100th net of 4p-a, 4p-b, 4p-cotton, 4p-lead; 2 seats ours (argmax) vs 2 seats bz:788 (argmax), 10 fixed deals (seed 300) × 4 rotations = 40 games each.
- Plus an ad-hoc head-to-head on 2026-12-09 (1v3, 2v2, 3v1 with 4p-b i400) and a fixed-seed 1v3 game recorded for the GUI.

## Decision rule
Bridge: results count only after both engines agree move by move over many greedy games. Benchmark: none set (a health check).

## Results
- Rules differences found by lockstep: mandatory Gloucester bonus in theirs (bridge disallows declining); £0 tiles (Pottery II/IV) in income shortfalls (user adopted theirs as ruling 13, RULES_VERSION 2); shortfall settlement order (harmless). After ruling 13: 300/300 greedy games matched.
- Calibration: native #788 vs 3 greedy, 40 seat-games: 100% wins, +28.5 VP [24.1, 33.0]. Via the bridge vs our greedy: 61.3 VP mean, 95% wins.
- A bridge bug (shortfall tile-removal matching at canal end) aborted ~1 game in 6; fixed, 0 aborts in the next 28 games, then 0 throughout xbench.
- First head-to-head (4p-b ~i400): ours about 124 VP vs BrassZero about 60 in all three lineups; BrassZero never won; our lone seat won every 1v3 game.
- xbench (`results/xbench_report.txt`): every benchmarked net from 4p-a i100 to 4p-lead i2000 won by +49 to +74 VP (± 2–7), 85–100% wins. No upward or downward trend after i400; e.g. 4p-b i100 +65.5 ± 4.9, i2200 +74.0 ± 4.0, i2600 +65.5 ± 3.9.
- BrassZero's seats scored more at a table with our nets (70.5 on the first deal) than in their own self-play (63.5).

## Verdict
The bridge is trustworthy (lockstep agreement) and our 4p nets are far beyond BrassZero #788. That passes the "incestuous self-play" check, but the benchmark saturated at once and can't separate our nets; it stayed a background health check only.

## Next
Not run against later nets (4p-styles, 4p-cont, search). Use only as a sanity check; don't use it to rank nets.

## Sources
`brass/data.nosync/xbench/` (per-net jsonl, meta, xbench.log, copied as `results/xbench.log`); `TRAINING_LESSONS.md` "Infrastructure lessons"; memory `brass-engine.md`; transcript d34fba56 14:44–18:12Z (2026-12-09). The 124-vs-60 head-to-head is from the assistant's summary (its raw output not recovered): medium confidence; xbench numbers are from files: high.
