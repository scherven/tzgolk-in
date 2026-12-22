---
id: 2026-12-18-mtg-draft-search-noleak
title: Draft search without the pool leak - blind vs profile vs leak
area: mtg
kind: test
status: done
started: 2026-12-18 20:55
ended: 2026-12-18 21:25
machine: mac
asked_by: user
recorded: reconstructed (job folder, BRIDGE_RUN.md, transcript)
related: [2026-12-18-mtg-bridge-phase0, 2026-12-18-mtg-bridge-run]
---

## Question
How much of search drafting's E3 win came from seeing other drafters' real pools? The user asked for the leak to be fixed eventually with a no-leak arm in the final test (12-17 15:51), then proposed the method: "can we try a search where it's no-leak, but it remember what you saw and what wheeled, and tries to develop profiles of the other players? rather than straight up cheating" (20:48).

## Setup
- Code: 9a7fce4 (`MTG_SEARCH_OPP=blind|profile|leak`): profile infers each seat's picks from wheels (pick model + inferred colours) and signals, and simulates hidden pools with a bot drafting to that profile.
- Job `mac-opp-arms`: `eval_battery.py bridge/phase0/opp.json` (`results/opp.json`); search sims 8 over the pretrained pick net, S0 scorer, judge gae08 i60, 12,000 deals per arm, vs pretrained-drafter decks.
- Inference accuracy (on heuristic drafts): wheel cards on the right seat 30–35% (chance 14%, real pools 70%); top-two colours right ~50% (chance 40%).

## Decision rule
Set before it ran (`mtg/BRIDGE_RUN.md`): profile ≥ blind + CI and ≥ 0.55 → search-profile becomes a tracked drafter (every gate + final eval); profile ≤ 0.52 → the 64.9% was the leak and search is dropped.

## Results
(`results/{blind,profile,leak}.json`, ±0.013)

| arm | predicted margin | real win |
|---|---|---|
| blind | +0.106 | 0.609 |
| profile | +0.109 | 0.615 |
| leak | +0.134 | 0.642 |

## Verdict
Search is strong without the leak (0.61 vs 0.64); the leak was worth ~3 points. Profile beat blind by only 0.6 points, inside the noise, so the first condition of the rule failed while the second (≥ 0.55) held: neither branch of the rule applied cleanly. The run tracked search-profile in every gate anyway, as a measurement only (d9cac51).

## Next
Search-profile was measured each bridge cycle (0.685–0.715 vs heuristic decks) and never beat the trained drafter, so distilling draft search was dropped. Better profiles (use the pick net, reason about upstream picks) were noted as a possible follow-up.

## Sources
- `mtg/data.nosync/bridge/phase0/opp*`, `runs/mac-opp-arms/log.jsonl`.
- `mtg/BRIDGE_RUN.md` ("Pre-set decisions").
- Transcript `4a81ad7f-…jsonl`: user 12-17 15:51 and 12-18 20:48; assistant 12-18 20:55, 21:28, 22:10 local.
- Confidence: high.
