---
id: 2026-12-12-brass-search-on-styles
title: Search at play time on 4p-styles (16 and 64 sims)
area: brass
kind: arena
status: done
started: 2026-12-12 10:58
ended: 2026-12-12 11:26
machine: mac
asked_by: user
recorded: reconstructed (bench/search_pick.jsonl, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-4p-search-playtime, 2026-12-10-brass-4p-styles, 2026-12-12-brass-4p-expert]
---

## Question
With search training dropped, how strong is the best net (4p-styles i3375) with search at play time? The user: "Yes, test it."

## Setup
- Code: `181ee31` (`brass/tools/search_pick.py --net 4p-styles --foils ... --picks visited --sims N`).
- `k=4,turns=10,pick=visited`, 1 seat, 300 deals, 12 threads.

## Decision rule
None set.

## Results
| 4p-styles plays with | vs 3 × 4p-a | vs 3 × i2603 | vs 3 × 4p-styles | s per decision |
|---|---|---|---|---|
| raw net | +3.95 ± 0.68 | +2.07 ± 0.54 | 0 | – |
| 16 sims | +7.80 ± 0.64 | +6.52 ± 0.52 | +5.68 ± 0.51 (win 43%) | ~0.06 |
| 64 sims | +9.94 ± 0.63 (win 52%) | not run | +8.16 ± 0.49 (win 52.5%) | ~0.2 |

`results/search_pick.jsonl` (last 7 rows). Time per decision is estimated from match time.

## Verdict
Strongest player measured, still rising at 64 sims. The 4p-a column is the fair one (the search models opponents as its own net). Not tested against BrassZero or people.

## Next
Proposed making 4p-styles + 64-sim search the GUI default (not confirmed in sources). Search on later 4p-cont nets was never measured. Later used as the "oracle" in [2026-12-16-brass-pottery-oracle].

## Sources
`brass/data.nosync/bench/search_pick.jsonl`; `selfplay/LEAGUE.md` "Search at play time on 4p-styles"; transcript d34fba56 16:07Z, 16:26Z Dec 12. High confidence.
