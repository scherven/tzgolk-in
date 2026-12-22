---
id: 2026-12-05-wingspan-handover-r1-ablation
title: Handover by round and round-1 ablation on c3b gen 9: where in the game the 18.7 points are lost
area: wingspan
kind: analysis
status: done
started: 2026-12-05 ~10:40
ended: 2026-12-05 12:43
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-c3-exploration-runs, 2026-12-05-wingspan-value-check-c3b9, 2026-12-05-wingspan-teacher-free-checks, 2026-12-06-wingspan-ppo1-gap-analysis]
---

<!-- wingspan-backfill -->

## Question

After the c3 runs were stopped ("okay. let's think of some more ideas.", 2026-12-05 10:31 local): is the gap to their net spread over the game or concentrated in one phase? Then: "Yes, probe round 1" (12:24): which kind of round-1 decision accounts for it?

## Setup

- `xarena --handover theirs:R|ours:R`: their net plays our seat for some rounds, our c3b gen 9 the rest; 100 pairs per arm, 14 arms (`data.nosync/experiments/handover/run.sh`, `analyse.py`).
- Round-1 ablation: `xarena --handover theirs:1 --handover-frames GROUP`, their net plays only one group of our round-1 decisions; 600 games (`data.nosync/experiments/r1-ablation/run.sh`, `analyse.py`). Code committed later in `f6ebb53`.

## Decision rule

Ablation threshold (logged): one group gains most of the +6.2.

## Results

- **`handover-c3b9`** (logged 2026-12-05 11:22:25): hypothesis: The gap to their net is spread over the game, or concentrated in one phase. Flag/setup: `xarena --handover theirs:R\|ours:R (their net plays our seat for some rounds), c3b gen9, 100 pairs each; data/experiments/handover`. Baseline: c3b gen9 all game (-18.7). Metric: our seat margin vs their net. Result: **-18.7** ± 2.2, n 1400. Threshold: none. Decision: **measured**. Note: theirs r1 then ours -11.6; theirs r1-2 -6.9; theirs r1-3 -3.3. ours r1 then theirs -11.5; ours r1-2 -14.0; ours r1-3 -16.3. Round 1 incl. setup costs ~9-11 of 18.7 pts (both chains), later rounds ~3 each. Tuck gap (-8.3) already -4.9 after only our r1. Setup: we keep 2.7 birds, they keep 1.9.
- **`r1-ablation-c3b9`** (logged 2026-12-05 12:43:05): hypothesis: One kind of round-1/setup decision accounts for the opening gap vs their net. Flag/setup: `xarena --handover theirs:1 --handover-frames GROUP`. Baseline: c3b gen9 all game, -17.4. Metric: paired margin gain when their net plays only that group in round 1. Result: **6.2** ± 1.3, n 600. Threshold: one group gains most of the +6.2. Decision: **reject**. Note: Setup alone +0.1 (birds -0.1, food -1.2, bonus -0.7); round-1 turns without setup +4.5; action +0.5, play +0.6, gather +1.1 (sum 2.2 < 4.5); action choice all game +2.3. No single decision kind: the gain comes from their round-1 decisions working together, and their setup only pays with their own follow-up (+1.6 synergy).

Raw: `results/handover_log.txt`.

## Verdict

Round 1 including setup costs ~9–11 of the 18.7 points (in both directions of the handover); later rounds ~3 each. No single decision kind explains round 1: the gain only comes when their round-1 decisions work together (a coherent opening), and their setup pays off only with their own follow-up (+1.6 synergy).

## Next

Led to the value check (`2026-12-05-wingspan-value-check-c3b9`) and the value-target comparison that produced the margin target (`2026-12-05-wingspan-c4a-margin-target-run`). The retrospective rates handover "the first diagnostic at any plateau". It was repeated teacher-free (`2026-12-05-wingspan-teacher-free-checks`) and on PPO (`2026-12-06-wingspan-ppo1-gap-analysis`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `handover-c3b9`, `r1-ablation-c3b9`; `wingspan/data.nosync/experiments/{handover,r1-ablation}/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 10:31, 11:15, 12:24 local).

