---
id: 2026-12-04-wingspan-rut-origin
title: Rut origin: is the food-heavy style put there by the greedy3 playout or by the bootstrap?
area: wingspan
kind: analysis
status: done
started: 2026-12-04 ~15:00
ended: 2026-12-04 16:46
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-c3a-xp-playout-run, 2026-12-04-wingspan-c3-exploration-runs, 2026-12-01-wingspan-i4-greedy3-playouts]
---

<!-- wingspan-backfill -->

## Question

c3a fell into c2d's rut despite the weaker greedy playout. Are the habits created by the greedy3 playout at all? The user approved the decisive arm: "Yes, test mix=0" (2026-12-04 16:02 local). A follow-up asked whether sampling moves all game (c3b) already changes gen 1.

## Setup

- `xarena --shadow`, seed 23, 200 games each: `mcts:200:rollout` (the bootstrap agent), c3a gen 1 at mix 0, gen 11 at mix 0 and at mix 0.5; profiled with `rut.py` (copied in `2026-12-04-wingspan-c3a-xp-playout-run/code/`). Profiles in `data.nosync/experiments/c3a-rut/profile-*.txt`.
- c3b-gen1-style: c3a gen 1 vs c3b gen 1, same shadow setup (`data.nosync/experiments/c3b-style/g01.txt`).

## Decision rule

Logged threshold: the hypothesis "greedy3 causes the style" holds only if the habits are absent before greedy3 touches training.

## Results

- **`c3a-rut-origin`** (logged 2026-12-04 16:08:17): hypothesis: c3a/c2d's style is put there by the greedy3 playout. Flag/setup: `xarena --shadow seed 23, 200 games each: mcts:200:rollout (bootstrap agent), c3a gen1 mix0, gen11 mix0, gen11 mix0.5`. Baseline: their net. Metric: action/upgrade rates, setup birds, bird-choice cosine. Result: **0.68**. Threshold: habits absent before greedy touches training. Decision: **reject: habits predate greedy**. Note: gen11 mix0 keeps habits (r2 food 35%, grass food->egg 68%) and is weaker (-21.2 vs -15.5). Random-rollout bootstrap already: food 28-30%/round vs 11-16%, grass upgrade 68% vs 34%, wetland 58% vs 90%, brown 9.7/game vs 27.7; gen1 (never saw greedy) the same. Training improved birds 23->32 but kept those habits; setup birds kept rose 1.9->2.8 (away from theirs 1.9). Bird-choice cosine to theirs 0.67-0.72 at every stage. Rut is seeded by the bootstrap and self-reinforcing in self-play
- **`c3b-gen1-style`** (logged 2026-12-04 16:46:30): hypothesis: whole-game sampling already changes the bootstrap-trained gen 1. Flag/setup: `c3a gen1 vs c3b gen1, xarena --shadow seed 23, 200 games each`. Baseline: c3a gen1. Metric: style distance to their net; margin. Result: **2.3**. Threshold: none. Decision: **measured**. Note: no change yet: distance 2.39 vs 2.30, r2 food 0.31 vs 0.31, grass up 0.80 vs 0.71, brown 14.6 vs 14.9/game; margin -24.6 vs -22.5. Watcher now runs --shadow per gen and writes genNNNN.style.json

## Verdict

Rejected: the habits predate greedy3. The random-rollout bootstrap already plays the style (food 28–30% of turns per round vs their 11–16%, grass upgrade 68% vs 34%, 9.7 brown powers per game vs 27.7), gen 1 (which never saw greedy) the same; training improved bird choice but kept the habits. The style is seeded by the bootstrap and reinforced in self-play. Whole-game sampling did not change gen 1 either.

## Next

Motivated c3d (uniform bootstrap) and the exploration bundle in `2026-12-04-wingspan-c3-exploration-runs`. Retrospective lesson: profile the bootstrap agent's and gen 1's style at the start of every run.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `c3a-rut-origin`, `c3b-gen1-style`; `wingspan/data.nosync/experiments/{c3a-rut,c3b-style}/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-04 16:02 local).

