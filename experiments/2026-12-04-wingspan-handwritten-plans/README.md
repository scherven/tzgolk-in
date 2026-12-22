---
id: 2026-12-04-wingspan-handwritten-plans
title: Hand-written round plans (prior tilt, card affinity) imposed on c3a gen 13
area: wingspan
kind: arena
status: done
started: 2026-12-04 ~17:55
ended: 2026-12-04 18:48
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-deep-search-probe, 2026-12-04-wingspan-c3-exploration-runs]
---

<!-- wingspan-backfill -->

## Question

The user asked for "a long-term strategy … one for each round and one for the game … Based on its cards, bonus cards, round bonuses, tray" and for plans with "second-order effects: a plan to gain food should cause the net to keep a one-cost forest bird in their hand over say a High-Point value bird." (2026-12-04 17:40, 17:52 local). Before learning plans: does imposing a fixed plan on the existing net help?

## Setup

- `src/plan.rs` plans 1–5 (engine, eggs, birds, brown, "theirs"), prior tilt `plank` 0.7/1.4, with and without card affinity; c3a gen 13 vs their net via xarena, seed 23, 200 games each. Drivers `data.nosync/experiments/plans/run.sh`, `run2.sh` (copied to `code/`).

## Decision rule

Logged threshold: a plan helps if it beats no-plan (−16.9 ± 2.4) by more than the CI.

## Results

- **`plans-handwritten`** (logged 2026-12-04 18:48:04): hypothesis: A hand-written round-by-round strategy plan (prior tilt, plus card affinity for keep/take/discard/play) on top of the net improves play vs their net. Flag/setup: `plan=1..5 (engine, eggs, birds, brown, theirs), plank 0.7/1.4, with and without affinity (src/plan.rs); c3a gen13, xarena seed 23, 200 games each`. Baseline: no plan: -16.9+-2.4. Metric: margin vs their net. Result: **-14.9** ± 2.3. Threshold: beat base by more than CI. Decision: **reject: no plan helps**. Note: tilt only: engine -20.7, eggs -23.0, birds -14.9, brown -17.9, theirs -23.1; strong engine -25.3, theirs -34.1. with affinity: engine -23.0, eggs -24.5, birds -17.3, brown -19.6, theirs -25.8 (style distance 1.35 - closest yet - but worst score). Imposing a style on a net that does not value it costs points; plans need to be learned (plan-conditioned value)

## Verdict

Rejected: no plan helps. The best (birds) was −14.9, inside the CI; strong tilts and the "theirs" plan lost up to 17 points. With affinity the style got closest to theirs (distance 1.35) but scored worst. Imposing a style on a net that does not value it costs points.

## Next

Plans had to be learned instead: c3e (`2026-12-04-wingspan-c3-exploration-runs`), which also failed. Retrospective: "Imposed plans all lose"; don't retry imposed plans.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `plans-handwritten`; `wingspan/data.nosync/experiments/plans/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-04 17:40, 17:52 local).

