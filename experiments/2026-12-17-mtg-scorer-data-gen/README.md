---
id: 2026-12-17-mtg-scorer-data-gen
title: Generating deck-scorer training data from our own games (scorer-gen-a, gen-a-mac)
area: mtg
kind: run
status: stopped
started: 2026-12-17 16:10
ended: 2026-12-18 11:28
machine: both
asked_by: user
recorded: reconstructed (job configs and logs, plan doc, BRIDGE_RUN.md, transcripts)
related: [2026-12-17-mtg-draft-reward-ab, 2026-12-17-mtg-fdn-play-gena, 2026-12-18-mtg-bridge-phase0]
---

## Question
Can we learn a deck scorer from our own games that predicts real results better than the 17Lands model, and how many games does it take? Question 1 of the 36-hour plan the user asked for ("Propose a test… for the next, say, 36 hours", 15:08; "Yeah go ahead", 15:20).

## Setup
- Code: `mtg/tools/scorer_gen.py`, `mtg/tools/scorer_fit.py` (07c6768 and after), `mtg/tools/scorer_housekeeping.py` (1b0a0e9), `selfplay/tools/job_chain.py` (87dab1f).
- PC job `scorer-gen-a`: `scorer_gen.py mtg/data.nosync/scorer/gen-a <fdn-ab3-dense-gae08 i60> --threads 12 --hours 27.5`. Each batch: 3,200 pools from mixed drafters (sampled imitation, imitation vs sampled, heuristic vs sampled), built by the builder to 40 cards, ~12,800 games played by the labeller.
- PC job `scorer-housekeeping`: gathers decks every 30 min into `scorer/gen-a-decks.jsonl` (the deck file `fdn-play-gena` trained on), fits at 12 h with C ∈ {0.01, 0.1, 1}.
- Mac: step `scorer-data` of the `mac-program` chain (`results/mac-program-chain.json`): same generator into `scorer/gen-a-mac`, seed base 500000, 19 h budget.
- Labeller gae08 i60; held out every 10th batch; configs in `results/`.

## Decision rule
From the plan: if the fitted scorer can't beat the 17Lands model on held-out games of ours, the deck signal is too weak and we rethink.

## Results
- PC: 72 batches (921,600 games) by 11:27 on 12-18, then paused. Mac: 74 batches in `scorer/gen-a-mac` (01:31–11:18).
- Fit on the Mac's 71 batches (`bridge/s0.report.json`, 227,200 decks, 89,496 held-out games):

| model | held-out log-loss gain vs coin | AUC |
|---|---|---|
| 17Lands model | 0.005 | 0.555 |
| ours, C 0.1 (76,700 fit games) | 0.040 | 0.658 |
| ours, C 0.3 (242,920) | 0.041 | 0.660 |
| ours, C 1.0 (818,287) | 0.041 | 0.661 |

## Verdict
Passed: our scorer is about 8× more informative than the 17Lands model on our games. Its learning curve is flat (77k → 818k games: AUC 0.658 → 0.661), so more labels of this kind won't help. All three data jobs were stopped at the bridge plan's approval (E1).

## Next
S0 (C 0.1) became the bridge run's starting scorer (`2026-12-18-mtg-bridge-phase0`). Don't generate more same-kind labels without a new reason (`NEXT_BRIDGE_IDEAS.md`).

## Sources
- `runs/scorer-gen-a/` (config, log.jsonl, status), `runs/scorer-housekeeping/`, `mtg/data.nosync/scorer/gen-a-mac/`, `bridge/s0.report.json`.
- `reports/Draft scorer and search plan 2026-12-17.md`; `mtg/BRIDGE_RUN.md` (E1).
- Transcript `4a81ad7f-…jsonl` user 15:08, 15:20 local; `cf083d75-…jsonl` progress 12-17 22:20.
- Confidence: high. The PC's own gen-a batches are not mirrored here; the 12 h fit from housekeeping was not found on the Mac.
