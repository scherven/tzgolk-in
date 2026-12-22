---
id: 2026-12-21-mtg-lab-forensics-games
title: Bridge run forensics - was training draft, build and play together right? (bridge2 study 01 and its queued games)
area: mtg
kind: analysis
status: stopped
started: 2026-12-21 18:20
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: reconstructed (mtg/research/bridge2/01-forensics.md draft, lab queue steps and logs; see Sources)
related: [2026-12-21-mtg-lab-scorer-arms, 2026-12-21-mtg-lab-ppo-noise, 2026-12-21-mtg-lab-avg-nets]
---

## Question
"what worked well about bridge and what didn't? is it smart to train all three parts together? how can we keep feeding feedback
between each part of the process so that it can learn as much as possible?" (user, 2026-12-21 18:06 local, session c33f5133).
Decides whether the next run trains draft/build/play jointly or in stages, and what to cut.

## Setup
- Mostly analysis of existing bridge-run data on the Mac (play run's 1.97M self-play games, label games, gates, final rooms), plus
  new games through the shared CPU queue.
- Code (uncommitted when recorded; snapshots in `code/`): `mtg/tools/pod_cell.py` (one arm of the final pod test),
  `net_drift.py`, `strength_curve.py`, `forensics_finish.py`, `greedy_build.py`.
- Queue steps (`code/queue-steps/`): `cpu/045-forensics-pod-fd-start` (the missing 2x2 cell: final drafter i03080 + start play
  net, rooms vs 7 heuristic seats, checked against `bridge/final/pod-gae08.jsonl`; running when the lane paused), queued
  `046-forensics-builders` (greedy vs heuristic builder in real games, c08@1 both seats, 2,500 deals, seed 7200),
  `050-forensics-edge-decks0` / `050-forensics-edge-drafted` (c08 vs i00000 on pre-run vs drafted decks, 2,500 deals each,
  seed 7100), `050-forensics-length` (`mtg-play7 stats` on one logged game, turns per game).
- Baselines: heuristic drafters/bots in rooms; start nets (gae08, pretrained drafter). Phase AI not an arm here.

## Decision rule
Set before each result (01-forensics.md):
- Coupling: noise-free correlation of deck strength between players >= 0.9 and a start-net scorer keeping >= 90% of the predictive
  gain => train in stages; below 0.8 => they must move together.
- 2x2: if draft and play add up, the missing cell is 0.800 (win-rate scale) / 0.840 (logit scale); an interaction counts only if
  its interval excludes 0 on both scales.
- Builder: greedy build at >= 0.52 with interval above 0.50 => use it everywhere, also in rooms; <= 0.50 => labels and gates used
  the worse builder.

## Results
Headlines from the draft report (95% intervals):
- The parts were never trained together: play training read a deck file that was never updated (no drafted deck in 1,966 iterations).
- Coupling: deck-strength correlation start->end 0.971 [0.954, 0.990] (it 0-200 vs 1,000-1,966); card values 0.98 +-0.02. A scorer
  from the first 200 iterations keeps 92-95% of the gain; from the start net's own label games 78-88%.
- 2x2 (757 of 1,000 rooms, 2,271 games per arm): heuristic draft 0.667 / 0.761; final drafter **0.804 [0.788, 0.820]** / 0.890
  (start / final play net). Interaction -0.7 points [-3.1, +1.7] (win rate), +0.22 [+0.07, +0.38] (logits).
- What worked: play PPO to ~it 600 (+70 Elo [+56, +81] in 6.3 h); one draft cycle (0.663 +-0.015 vs start drafter). Draft loop after
  cycle 0: 22.5 h, 0.4996 +-0.006 per cycle. Waste: 7.7 h duplicate games, 26 h idle PC.
- Builder, prediction: greedy beats the room's heuristic build of the same pool 0.585-0.619.
- Builder in real games (`021-forensics-builders`, ended 2026-12-22 00:28; c08 at temperature 1 on both seats): **the greedy build wins 0.599 [0.575, 0.623] over 1,240 deals**
  that pair the two builders (`mtg/tools/forensics_finish.py`). By the rule: use it everywhere, also in rooms.
- Queue stopped on 2026-12-22 at 00:29 on the user's word; unfinished steps wait in their queues and resume from their files.

## Verdict
Coupling rule: train in stages, with one early scorer refresh. 2x2: draft and play gains add up (no reinforcement by the rule). The
builder and the final net's edge on drafted vs pre-run decks are unverified until the queued games run; the last 243 rooms of the
2x2 were cut when the queue paused (~20:33 local, Mac swap 94% full).

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (the final net's edge on drafted decks, game lengths) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Queued: `046-forensics-builders`, `050-forensics-edge-decks0`, `050-forensics-edge-drafted`, `050-forensics-length`; finish
`045-forensics-pod-fd-start`. See `mtg/research/bridge2/01-forensics.md` "What this means for the next run" (stages; drop label
games; refresh the scorer after a large play gain only; settle the builder). Do not rerun the coupling analysis without new data.

## Sources
- Certain: `mtg/data.nosync/lab/queue/cpu/*forensics*` (step JSON, logs); `runs/lab-cpu/log.jsonl`.
- All numbers: `mtg/research/bridge2/01-forensics.md` (untracked draft, 20:51); its underlying data under
  `mtg/data.nosync/bridge/forensics/` and `bridge/final/` (not copied). The analysis outside the queue was run by an agent of
  session c33f5133; its inline commands were not reconstructed here.
