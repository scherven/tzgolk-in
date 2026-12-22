---
id: 2026-09-09-tzolkin-net-checkpoint-duels
title: Is there a better champion checkpoint or blend? Blend sweep, p4500 vs p2000 (d2-steps), mfull8000 vs p2000 (d2-full)
area: tzolkin
kind: arena
status: stopped
started: 2026-09-09 21:55
ended: 2026-09-09 23:09
machine: mac
asked_by: agent
recorded: reconstructed (rs/docs/FINDINGS-net.md N54, N55, N62a, N63; race and valprobe files; transcripts; see Sources)
related: [2026-09-09-tzolkin-net-full-buffer-retrain, 2026-09-09-tzolkin-net-f8-full-vs-champion]
---

## Question
With an honest probe set available (gen0020-007), is p2000 — picked because it was the first export — the best checkpoint, and is @0.5 the right blend? And how big an offline policy-CE gain is needed before the arena can see it?

## Setup
- Blend sweep (N54): `valprobe` on gen0020-007, 15,419 positions, p2000@0.2..1.0.
- Step comparison (N55): p2000, p4500, m3000, m8000 on 15,306 policy nodes.
- `d2-steps`: `mcts:2048:p4500@0.5:cp=0.06,pri=eval` vs `mcts:2048:p2000@0.5:cp=0.06,pri=eval`, solo (paired), conc 6, seed 17000000.
- `d2-full`: first `mfull4250@0.5` vs `p2000@0.5` (seed 18000000), retargeted to `mfull8000@0.5` when that finished (old file kept as `d2-full-4250.jsonl`).
- Commands verbatim in `code/blend_steps_probes_and_duels.sh`.

## Decision rule
None preset; after N63 the agent set a calibration: Priors::OnePly → p2000 is 0.1128 nats and worth +9.24, so ~82 points per nat.

## Results
Blend (N54, `results/valprobe-blendsweep.txt`): @0.2 0.2687, @0.3 0.2649, @0.4 0.2622, **@0.5 0.2606**, **@0.6 0.2602**, @0.7 0.2610, @1.0 0.2702 (= heuristic exactly). Flat optimum; @0.5 within 0.0004 → no race, spec unchanged. mfull8000's optimum is @0.60-0.65, worth 0.0009 (N62a).

Policy (N55): p2000 CE 0.8727 / T1 0.662; **p4500 0.8563 / 0.673**; m3000 0.8599 / 0.670; m8000 0.8682 / 0.671; one-ply 0.9855 / 0.580. SMALL's value peaks by 2,000 steps (p4500 @0.5 0.2620).

`d2-steps` (`results/d2-steps.*`): **6 blocks / 24 games, −0.031 (−2.069, +2.007), win 0.312** — p4500 is not an upgrade (N63).

`d2-full`: **0 blocks.** It was started ~22:25 EDT, retargeted to mfull8000 ~22:40, and both remaining races (d2-steps, d2-full) were killed by the coordinator at 23:09 EDT when the session ended (usage limit). Linear prediction for mfull8000 was ~+2.5, needing ~24 blocks to resolve.

## Verdict
p2000@0.5 stays the champion. A 0.016-nat CE gain predicts ~+1.3 points, inside a 6-block race's noise, and measured −0.03. The mfull8000 question (best prior by 0.030 nats) was **never answered in the arena**.

## Next
The user then ran gen0022 (trained from p2000 on fresh p2000 self-play) against p2000 and got +2.71 (+2.04, +3.38) at 100 blocks — new data from a stronger player moved the needle where more steps on old data did not (self-play loop records). If mfull8000 or sfull8000 is ever revisited, `d2-full` is the race to run: `mcts:2048:mfull8000@0.5:cp=0.06,pri=eval` vs `mcts:2048:p2000@0.5:cp=0.06,pri=eval`, ~24+ blocks.

## Sources
- `rs/docs/FINDINGS-net.md` N54, N55, N62a, N63 (commit `e913eb8`).
- `rs/data.nosync/races/{d2-steps,d2-full}.{jsonl,txt}`, `d2-full-4250.jsonl`, `valprobe-blendsweep.txt`, `valprobe-steps*.txt`, `valprobe-blend-mfull.txt` copied to `results/` (d2-full files empty). d2-steps recomputed from JSONL: 6 blk −0.031 (−2.069, +2.007).
- `c022ad4d-…/subagents/agent-a50a9de5bbb658e7e.jsonl`; main transcript `c022ad4d-….jsonl` 09-10 03:09-03:12 UTC (races stopped; p4500 result relayed) and 15:40 UTC (gen0022 +2.71).
