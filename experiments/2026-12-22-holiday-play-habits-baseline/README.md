---
id: 2026-12-22-holiday-play-habits-baseline
title: Obvious mistakes, instants, attacks and blocks of the players the holiday nets will be compared with
area: mtg
kind: audit
status: done
started: 2026-12-22 14:14
ended: 2026-12-22 14:24
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-floor-overrule-playouts, 2026-12-22-mtg-rules-floor, 2026-12-21-mtg-phase-ai-noeffect, 2026-12-22-holiday-puzzle-baseline]
---

## Question
How often do the old net, the rules floor and phase's AI make obvious mistakes, and when do they cast instants? User, 2026-12-22: "Also record its
obvious mistakes, how it does with instants, etc". The holiday report page shows each finished net next to them.

## Setup
- `python3.12 mtg/tools/play_habits.py --baseline`: 400 traced games per player against `phase:hard`, seed 20261224, FDN, 400 human decks (every tenth of
  the first 4,000 in `human/fdn-decks.jsonl`), so the same deals for each. Whole floor (`MTG_FLOOR_QUICK=0`), program built 2026-12-22 13:43 (67b16c33ba).
- Players: net i00080 with `+floor` and without, `floor`, `phase:hard`.
- Mistakes are the floor auditor's notes, once a turn. Changed on top: a missed win counts only if the game wasn't won that turn; an avoidable loss only
  if it lost that turn or the next; a missed land is counted from the options, because the auditor also notes a land played after a spell; triggers, and
  planeswalker abilities called "harmful", are left out (the auditor doesn't count loyalty). About 20 counted cases were read by hand.
- `code/test_habits.py` checks the counting on made-up games, `code/test_report.py` the page's data (from the repo root; the second wants a scratch folder).

## Decision rule
None: a yardstick. For later nets, `holiday_report.py` flags a rise of all mistakes beyond 3 standard errors.

## Results
Mistakes per 100 games:

| Player | All | Missed win | Avoidable loss | Risky attack | Wasted | No land | Wrong land | Mana unused | Too early | Opening hand |
|---|---|---|---|---|---|---|---|---|---|---|
| Old net, with the floor | 63 | 0 | 0 | 0.5 | 4 | 9.2 | 5.5 | 6 | 37 | 0.2 |
| Old net, without it | 280 | 2 | 1.8 | 1.2 | 29 | 83 | 22 | 9.5 | 126 | 6.2 |
| The floor alone | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Phase's AI | 406 | 7 | 8 | 10 | 59 | 0 | 62 | 0 | 261 | 0 |

Instants:

| Player | A game | Of those drawn | Own main phase | Rest of own turn | Opponent's turn | In response | Wasted | Flash on opponent's turn |
|---|---|---|---|---|---|---|---|---|
| Old net, with the floor | 1.95 | 80% | 62% | 18% | 8% | 12% | 0.3% | 5% |
| Old net, without it | 1.90 | 79% | 45% | 35% | 8% | 12% | 1.2% | 2% |
| The floor alone | 2.09 | 81% | 86% | 5% | 3% | 7% | 0.0% | 1% |
| Phase's AI | 2.16 | 84% | 16% | 76% | 3% | 5% | 9.1% | 0% |

Attacks and blocks are close to each other: all four attack with everything in 68 to 74% of the turns they could attack, and block in 47 to 60% of the
chances. Everything is in `results/habits.json`.

## Verdict
The floor removes about three quarters of the old net's obvious mistakes. It doesn't teach it instants: 80% of them go on its own turn or main phase, and
flash cards are almost never kept for the opponent's turn, as PLAY_NOTHING_REPORT.md found. Phase's 9.1% wasted matches the 9.6% measured there.

Limits: the judge is the floor itself, so the floor alone scores 0 by definition, and what the floor doesn't know isn't counted. One opponent, one set.
A net trained on the floor always plays with it, so what it would do alone can't be shown.

## Next
Each check-in measures the nets of finished runs the same way.

## Sources
`results/habits.json`; `mtg/tools/play_habits.py`. The games were deleted after counting (same seed and program give them again).
