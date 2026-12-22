---
id: 2026-12-21-mtg-lab-avg-nets
title: Weight-averaged play nets vs c08, and the plateau ladder of averaged windows
area: mtg
kind: arena
status: stopped
started: 2026-12-21 18:16
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: reconstructed (lab queue logs, transcript c33f5133, mtg/research/bridge2/03-ppo-noise.md; see Sources)
related: [2026-12-21-mtg-lab-ppo-noise]
---

## Question
Does averaging the weights of the bridge run's late play nets beat the final net c08, and was the run still climbing after iteration
~1,000 (average of a later window vs an earlier one)? It decides whether weight averaging (or calmer updates) goes into the next run.
Part of the user's 2026-12-21 18:06 local request ("can we try bigger nets, more training, etc or is a paradigm shift needed?",
session c33f5133).

## Setup
- Code: commit `7000577` `mtg/tools/avg_nets.py` (average of safetensors nets), `mtg-play arena`; commit `861abe9` added
  `ppo.py --avg N` (running weight average in the trainer) as a result of this test.
- Nets: `mtg/data.nosync/lab/nets/avg-1060-1960.safetensors` (91 nets), `avg-1770-1960` (20 nets), `avg-1510-1950`, `avg-1060-1500`,
  `avg-610-1050`, `avg-160-600`; c08 = `runs/bridge-play/nets/i01960.safetensors`.
- Steps (`code/queue-steps/`): `cpu/010-arena-avg-1060-1960-vs-c08`, `cpu/010-arena-avg-1770-1960-vs-c08` (mtg-play7, 1,500 deals x
  2 seats, seed 12210), `cpu/024-win-1510-vs-1060` (mtg-play8, 2,000 deals, seed 12301); queued `046-win-1060-vs-610`,
  `047-win-610-vs-160`, `047-avg-vs-heuristic`, `047-c08-vs-heuristic` (1,000 deals vs `bot:heuristic`). FDN, CPU lane 6 threads.
- No phase-AI arm in these steps (heuristic-bot arms queued).

## Decision rule
From 03-ppo-noise.md rule 2b (written 19:08 local, before the window ladder ran): average of the later window vs the earlier one,
3,000 deals; above 50% by more than the interval = the run was still climbing, so calmer updates should keep climbing; inside the
interval = the centre stood still, and calmer updates only win back what the noise costs. (The main session ran it as
i1510-1950 vs i1060-1500 over 2,000 deals.) No rule written for the two avg-vs-c08 arenas.

## Results
`results/arenas.jsonl` (verbatim arena JSON):

| A | B | games | win of A | margin |
|---|---|---|---|---|
| avg-1060-1960 (91 nets) | c08 | 3,000 | **0.525 +-0.012** | +0.099 +-0.047 |
| avg-1770-1960 (20 nets) | c08 | 3,000 | 0.511 +-0.011 | +0.045 +-0.045 |
| avg-1510-1950 | avg-1060-1500 | 4,000 | **0.507 +-0.010** | +0.029 +-0.041 |

## Verdict
Averaging 91 late nets beats c08 by 2.5 points (interval clear of 50%); averaging 20 only by an inconclusive 1.1. The later window's
centre is not clearly better than the earlier one: the centre "stood still" (rule 2b), consistent with the noise study's view that
plateau nets are a noise cloud around a slowly moving centre (~1 point per 400,000 games). Weight averaging was added to the trainer
(`861abe9`). The earlier rungs of the ladder and the heuristic-bot arms were not run yet.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (the other averaging windows, against the heuristic) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Queued, not run when the lanes paused (~20:33 local): `046-win-1060-vs-610`, `047-win-610-vs-160`, `047-avg-vs-heuristic`,
`047-c08-vs-heuristic`. Use `ppo.py --avg` in the next play run rather than re-running averaging arenas.

## Sources
- Certain: `mtg/data.nosync/lab/queue/cpu/010-*.log`, `024-*.log` and `.done`, `runs/lab-cpu/log.jsonl`.
- Rule text: `mtg/research/bridge2/03-ppo-noise.md` (untracked draft). Commit messages of `7000577`, `861abe9`.
- Transcript `c33f5133-...jsonl`, 23:23 UTC: "Both weight-averaging matches have finished ... They decide which training fixes are worth trying."
