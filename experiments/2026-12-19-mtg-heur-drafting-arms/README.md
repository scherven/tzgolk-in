---
id: 2026-12-19-mtg-heur-drafting-arms
title: Drafting arms — which card-value tables win pods for our heuristic (rounds 2 and 2b)
area: mtg
kind: arena
status: done
started: 2026-12-19 01:00
ended: 2026-12-19 06:38
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_REPORT.md, scoring output in transcript 4a81ad7f, steps files; see Sources)
related: [2026-12-19-mtg-heur-selfplay-values, 2026-12-19-mtg-heur-ga-values]
---

## Question
Do card values that agree better with humans actually win more games when our heuristic drafts, builds and plays with them? Do build quotas help? The user asked to "think about ways to tune the draft and play heuristics better". This test checked the yardstick results in 2026-12-19-mtg-heur-selfplay-values against real wins.

## Setup
- Code:
  - commit 9941d19: `heuristic[:values=PATH][:creatures=N][:twos=N][:lands=curve]` and `mtg/tools/values_file.py`;
  - `lab_job.py`.
- Round 2: trainctl job `heur-lab-r2` (`code/r2-steps.json`). Steps 6–20 build the value files; then 16 `draft-*` arms.
- Round 2b: job `heur-lab-r2b` (`code/r2b-steps.json`). It fixes the land bug by leaving lands on the old values, and adds arms.
- Each arm: 1,500 rooms, seed 3003. Pods are `<arm>*4,heuristic*4`, binary `heur-lab/bin/mtg2`, 12 threads. Our heuristic plays every game. About 11k variant-vs-standard games per arm, ±0.9 points.
- Values came from seed-1001 self-play; arms use seed 3003, so deals are different.
- Scoring: `code/score_r2.sh` and `code/score_r2b.sh`, inline Python recovered from the transcript.
- Data: `mtg/data.nosync/heur-lab/r2/draft-*.jsonl`, about 300 MB each.
- Phase-AI arm: phase's card evaluator (`phaseq`) as a value table. Phase's own drafter was measured in 2026-12-18-mtg-phase-ai-drafter-review.

## Decision rule
None set before. Reading: an arm is better than the standard heuristic if its win rate is above 0.5 by more than the CI.

## Results
Variant seats' game win rate against standard heuristic seats.

| Arm (values file) | Win | Games |
|---|---|---|
| sp-heur (heuristic self-play GIH) | **0.713** ±0.009 | 10,836 |
| sp-heur + quotas (r2b) | **0.715** ±0.009 | 10,781 |
| sp-comb-iwd (net+phase iwd, r2b) | 0.643 | 11,424 |
| txt-heur (text model fitted to heur self-play) | 0.634 | 11,511 |
| sp-phase-iwd | 0.609 | 11,688 |
| sp-net-iwd | 0.605 | 11,621 |
| sp-phasedecks-iwd | 0.601 | 11,656 |
| sp-net (GIH form) | 0.581 | 11,844 |
| sp-phase-quota | 0.577 | 11,880 |
| txt-phase | 0.574 | 11,850 |
| sp-phase | 0.569 | 11,900 |
| sp-phasedecks | 0.561 | 11,946 |
| txt-net | 0.554 | 11,841 |
| quota only (16 creatures, 5 twos, lands by curve) | 0.520 | 11,986 |
| phaseq (phase's card evaluator) | 0.396 | 11,634 |
| oracle17l-nl-quota (17Lands GIH, lands fixed, quotas) | 0.397 | 11,738 |
| rules2-nl-quota | 0.389 | 11,591 |
| rules2-quota | 0.382 | 11,600 |
| rules2 | 0.362 | 11,415 |
| oracle17l-nl (17Lands GIH, lands fixed) | 0.359 | 11,457 |
| oracle17l (land bug: 19.4 lands, 11.1 creatures) | 0.292 | 10,943 |

All CIs are about ±0.009.

## Verdict
- Values measured from the pilot's own games win most (71%).
- Human values lose (36–40%) because our heuristic can't use tricks and cheap interaction.
- Agreeing with humans doesn't win by itself. The drafter's values must come from the player that pilots the deck.
- Quotas alone add 2 points.
- The `values=` land bug was real and was fixed by a workaround. The code fix in `heuristic.rs` was noted as "not built yet".

## Next
- The "self-consistent heuristic" loop and the GA (2026-12-19-mtg-heur-ga-values).
- Don't draft with 17Lands values for this player.
- Don't re-run without the land fix.

## Sources
- `mtg/HEURISTIC_REPORT.md` "Drafting arms" (44a6f44).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`. The scoring outputs at 2026-12-19 08:57 and 11:38 UTC are quoted in full in the table above.
- Steps files are copied from `mtg/data.nosync/heur-lab/`.
- High confidence.
