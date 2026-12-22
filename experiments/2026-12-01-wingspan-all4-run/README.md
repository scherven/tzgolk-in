---
id: 2026-12-01-wingspan-all4-run
title: all4: first long run, 4 players with every card set (stopped after gen 2 regressed)
area: wingspan
kind: run
status: stopped
started: 2026-12-01 ~02:00 (overnight; exact time unknown)
ended: 2026-12-01 ~08:30
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-11-30-wingspan-proof-run, 2026-12-01-wingspan-frozen-bench-data]
---

<!-- wingspan-backfill -->

## Question

First real training run: can the ladder learn 4-player Wingspan with every expansion and promo pack? The user's instruction that night: "if the training run stops, just keep training, you know. just keep it going." (2026-11-30 21:51 local).

## Setup

- Code: `tools/ladder.py`, `tools/train_forever.py`, `tools/watchdog.sh` (`6d314df`), engine and encoder v6 as of 2026-12-01.
- Run `all4`: 4 players, `--sets all` (core, European, Oceania, Asia, Americas, 6 promo packs), 200 sims; bootstrap 4,000 rollout-MCTS games, then 3,000 games per generation, train, gate vs best and vs a fixed `mcts:200:rollout` anchor (from `wingspan/MORNING.md`).
- Window ~700k records (~2,200 games); gate passes at win share ≥ 0.25.

## Decision rule

none set.

## Results

- Gen 2 regressed. The raw-policy panel (policy vs 3 random players) fell from 0.556 to 0.406 (`IMPROVEMENT-PLAN.md`, Panel (b)).
- Code review afterwards confirmed three bugs (`IMPROVEMENT-PLAN.md`, transcript 2026-12-01 08:48 local):
  1. card dropout without 1/(1−p) rescale (`train.py:78-81`), so at inference the net saw ~2× the card signal it trained on;
  2. the window (~2,200 games) was shorter than one generation (3,000 games), so gen 2 never saw the rollout games;
  3. the gate let regressions drift in: it needed only 0.25 win share, and training continued from rejected nets.
- The run and its data (8.5 GB) were deleted at the user's request. No per-generation numbers survive.

## Verdict

A regression caused by pipeline bugs, not by the idea. It showed that nothing could be attributed: no frozen data, no fixed panel, no log of what changed.

## Next

The user's response: "stop the current run and clear anything related to it ... think about ideas to improve its quality" (2026-12-01 08:32) and "make sure to set things up in a way such that we can tell what gave which improvement" (08:39). That became `wingspan/IMPROVEMENT-PLAN.md` (attribution-first: default-off flags, frozen benchmark data, explog) and the Tier 0–2 experiments from 2026-12-01 on.

## Sources

- `wingspan/MORNING.md` (run description), `wingspan/IMPROVEMENT-PLAN.md` (facts, panel numbers, bugs).
- session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-01; user messages at 07:50 "did gen2 go backwards?…" and 08:32; the assistant's 08:48 summary).
- Memory note `wingspan-training-improvement.md`.
- Confidence: the bugs and the panel drop are documented. The start time and the per-generation numbers are lost (the run folder was deleted).

