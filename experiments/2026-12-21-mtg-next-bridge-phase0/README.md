---
id: 2026-12-21-mtg-next-bridge-phase0
title: Phase 0 tests for the next bridge run - departures, self-pods, card swaps, sims ladder
area: mtg
kind: test
status: stopped
started: 2026-12-21 13:44
ended: 2026-12-21 21:35
machine: mac
asked_by: user
recorded: reconstructed (job output, committed code, transcript); status as of 2026-12-21 20:55
related: [2026-12-21-mtg-bridge-final-eval, 2026-12-21-mtg-play-expert, 2026-12-18-mtg-bridge-run]
---

## Question
Which of the ideas in `mtg/NEXT_BRIDGE_IDEAS.md` go into the next run? User: "think of ideas for the next bridge run to make everything better" (11:29), then "run them. I agree also with 4, even if it's slower it should always be training and playing against itself. Also very interested in 2." (13:27).
1. Departure breakdown (idea 2): where does search overrule the net?
2. Self-pods (idea 4): does the final drafter keep its edge with copies of itself in the pod?
3. Card-swap pilot (idea 3): are paired one-card ablations a usable draft reward?
4. Sims ladder (idea 1): does search's gain over the net grow past 32 sims?

## Setup
- Code: `mtg/tools/phase0.py`, `departures.py`, `ablate.py` (0bbcd54); one resumable trainctl job `phase0` (`results/run-config.json`), 8 threads, nice 15, binaries `heur-lab/bin/mtg8`, `mtg-play7`. Output in `mtg/data.nosync/bridge/phase0/`.
- Nets: final play c08 (`bridge-play/nets/i01960`), final drafter (`bridge-draft/nets/i03080`); decks = final drafter's; no 17Lands data.
- Departures: 600 self-play games (12 chunks), a quarter of decisions searched (sims 32, CRN), seeds 700000+.
- Self-pods: rooms (1,000 each) `joint*4,heuristic*4`, `joint*7,heuristic*1`, `joint*1,hd*7`, `joint*4,hd*4`, `joint*7,hd*1` (joint = final drafter + c08; hd = heuristic draft + c08).
- Card swaps: 200 decks × 5 cards swapped for a basic, 4 opponents × 10 deals, paired (4,800 tasks).
- Sims ladder: `search:c08@sims={16,64,128},k=4,end=1,same=1,cs=0.3` vs `net:c08`, 100 deals (32 sims is the bridge final's `search.json`).

## Decision rule
From `NEXT_BRIDGE_IDEAS.md`, before running: sims — growing gain → many expert-iteration rounds; flat after 32 → expect one or two rounds of gain. Self-pods — if the edge collapses as copies are added, league pods are worth it. Card swaps — if a scorer fitted on ablations beats the current scorer by ≥ 2× on held-out paired games, the next draft layer trains on it; otherwise drop it. Departures — no rule (analysis).

## Results
**Departures** (`results/departures.md`): 8,426 searched decisions with >1 legal move; 5,489 confident; search departs on 845 (15.4%). Mostly own Main1 (20.3%); upkeep 7.8%, draw 5.3%. Largest classes: cast→cast 153, cast→pass 104, pass→cast 70, land plays ~250. Under-used by the net: activated abilities (Squad Rallier, Hungry Ghoul, Cathar Commando), instants (Luminous Rebuke, Burst Lightning). Search only covers priority decisions, so nothing on attacks/blocks.

**Self-pods** (`results/self-*.json`; 1-copy numbers are the bridge final's pod):

| copies of the drafter | vs heuristic seats | vs heuristic draft + same play net |
|---|---|---|
| 1 | 0.892 ±0.011 | 0.740 ±0.016 |
| 4 | 0.868 ±0.008 | 0.699 ±0.010 |
| 7 | 0.873 ±0.012 | 0.725 ±0.016 |

**Card swaps** (`results/ablate.json`, `results/ablate.md`): 1,000 deck-cards, 204 names; mean value +0.009; paired SE 0.085 per card; signal SD 0.0; split-half r −0.007; r with scorer weights 0.33.

**Sims ladder** (100 deals, ±0.05):

| sims | win vs c08 | margin |
|---|---|---|
| 16 | 0.525 | +0.10 |
| 32 (bridge final) | 0.580 | +0.32 |
| 64 | 0.580 | +0.32 |
| 128 | no result: stopped 21:35 | |

## Verdict
Departures: done; search overrules the net mostly on main-phase cast/hold and land choices. "Hold the land" may be a search blind spot and is unverified. Self-pods: the edge drops only 2–4 points, no collapse, so the rule does not force league pods; they go in anyway because the user wants self-play. Card swaps: failed the rule (no measurable per-card signal at this scale) and are dropped as a reward. Sims ladder: **unresolved**. sims-64 returned exactly the same win and margin as the 32-sim arena (0.580, +0.32, identical CIs). That may mean the sims setting is not taking effect or the runs were identical, and it is under investigation; until then neither the 32- nor 64-sim number should be trusted as distinct measurements.

## Next
sims-128 was stopped unfinished on 2026-12-21 at the user's request: suspended partway, it held 13 GB while swap was nearly full. It saves nothing until it ends, so `trainctl.py start phase0` reruns that piece from the start (the 10 others are kept). Still pending: sims-128 and the sims-64 investigation. Then a go/no-go per idea for the next bridge run (league pods in; ablation reward out; departure follow-up on land holds and combat search).

## Sources
- `mtg/data.nosync/bridge/phase0/` (departures.md, ablate.*, self-*.json, sims-*.json, logs), `runs/phase0/status.json` ("sims-128", 10 of 11 pieces at 17:29).
- Transcript `4a81ad7f-…jsonl`: user 11:29, 13:27 local; assistant 13:44, 17:25, 19:37 local.
- Smoke outputs in `experiments/recovered/scratch/619014157578/scratchpad/{dep-smoke,abl-smoke,p0smoke}` (not results).
- Confidence: high for finished pieces; sims ladder flagged above.
