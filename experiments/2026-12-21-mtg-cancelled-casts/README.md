---
id: 2026-12-21-mtg-cancelled-casts
title: How many decisions go into spells that are started and then cancelled
area: mtg
kind: audit
status: done
started: 2026-12-21 22:01
ended: 2026-12-21 22:04
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-play-expert, 2026-12-21-mtg-lab-forensics-games]
---

## Question
The audit of play-expert on the PC found that the play nets often start a spell and cancel it as soon as they see the targets (26% of casts in
its rooms). Each such cast costs two or more decisions and changes nothing in the game. How much of our self-play is spent on this? It is an input
for "is it possible to speed up any more parts of the process?" (the user, 2026-12-21).

## Setup
- `code/cancelled.py` over stored self-play of the final bridge net c08 (`bridge-play/nets/i01960`): 3,000 games in
  `mtg/data.nosync/lab/net-study/hold-c08`, both seats, moves sampled at temperature 1 as in training.
- A cast or ability counts as cancelled when the same seat picks "cancel" before its next priority decision. Its decisions are the cast itself,
  every step inside it and the cancel.
- No new games, so no arm for phase's AI.

## Decision rule
None set. It only sizes a possible speedup.

## Results
| | |
|---|---|
| decisions | 241,915 (80.6 per game) |
| casts and abilities started | 58,554 |
| cancelled | 8,436 = 14.4% (spells 5,190 of 49,473 = 10.5%; abilities 3,239 of 9,081 = 35.7%) |
| decisions spent on cancelled ones | 17,454 = 7.2% of all |
| decisions that offer "cancel" | 8.5% |

Where they are cancelled: 7,903 at the first choice after the cast, 471 after a target was chosen, 62 later.

A first version read `act.u16` as a card id and gave nonsense (more cancels than casts). It is the position in the decision's own list.

## Verdict
7% of all decisions, and of the training rows made from them, go into casts that are taken back. That is the most a fix could save. Most of these
decisions are cheap for the engine, so the time saved is probably less than 7%.

## Next
- Idea for a next play run, not built: offer each cast together with its target as one option, or leave cancelled casts out of the training rows.
- The net can't see the targets when it chooses a cast. That is why it looks and goes back. It is information it could be given up front.

## Sources
- `code/cancelled.py`, run 2026-12-21 22:03, and 22:10 with spells and abilities apart.
- `reports/play-expert audit 2026-12-21.md` (the PC's audit).
