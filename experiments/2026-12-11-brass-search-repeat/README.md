---
id: 2026-12-11-brass-search-repeat
title: Are the search's departures from the net repeatable across search seeds?
area: brass
kind: probe
status: done
started: 2026-12-11 22:40
ended: 2026-12-11 23:05
machine: mac
asked_by: user
recorded: reconstructed (bench/search-repeat, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-distill-target-check, 2026-12-11-brass-distill-probe64]
---

## Question
The search's gain comes from the ~14% of confident turns where it disagrees with the net. If a second search with another seed makes a different choice, the targets are noise; if it agrees, the signal is real. The user: "Yes, test it."

## Setup
- Code: `c7dafe6` (`brass/tools/search_repeat.py`, `seed` option in `selfplay/src/search.rs`).
- 80 games of i2603, 9,920 identical positions, k 4, 10 turns; searched 4× at 16 sims, 2× at 64, 2× at 256, different seeds. Data `brass/data.nosync/bench/search-repeat/g80-s*-k4-r*` (265 MB, not copied).

## Decision rule
Stated: if it changes its mind, targets are noisy and need more sims; if consistent, the net needs more data or better inputs. Drop distillation if neither fix looks affordable.

## Results
| Sims | departs from net's top move | second search departs to the same move | same, confident (≥ 0.9) | s per 80 games |
|---|---|---|---|---|
| 16 | 24% | 34% | 42% | 49 |
| 64 | 21% | 48% | 64% | 164 |
| 256 | 27% | 57% | 72% | 647 |

A 256-sim search agrees with 54% of the confident 16-sim departures and 76% of the 64-sim ones.

## Verdict
At 16 sims the targets trained on were about half noise exactly where they had something to teach; 64 is the better trade. Even 256 isn't fully consistent (only 4 Gumbel-sampled candidates).

## Next
Repeat the offline probe with 64-sim targets and 5× the games ([2026-12-11-brass-distill-probe64]).

## Sources
`selfplay/LEAGUE.md` table; transcript d34fba56 04:05Z Dec 12 (assistant report). The raw per-seed outputs are in the search-repeat folders. High confidence.
