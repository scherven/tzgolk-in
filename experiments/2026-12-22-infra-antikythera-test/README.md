---
id: 2026-12-22-infra-antikythera-test
title: Antikythera against phase - speed and rulings
area: infra
kind: test
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-infra-fast-engine-survey, 2026-12-22-infra-compact-fdn-engine]
---

## Question
User, 2026-12-22: "Yeah let's do it. Test it on the PC as well." Is Antikythera really 50 to 100 times as fast as phase on our FDN decks, and does it judge the same positions the same way?

## Setup
Antikythera 55367f25 (2026-12-20), copied to `mtg/data.nosync/engines/antikythera`; its one build script only packs its card files. Our timing program is `code/bench`.
- Speed, whole games: random against random on human FDN decks, processor time per game, per turn and per decision. phase: `mtg-play arena --a random --b random`. Same computer, one thread and several.
- Speed, look-ahead: copy a game, deal the hidden cards anew, play one option to its end; the same for phase from the floor's profile.
- Rulings: our 97 puzzles and the findings in `mtg/FDN_AUDIT.md`.
- Mac and PC. The PC is running model-tests-3, so its timings are taken with one or two threads beside that.

## Decision rule
Set before any result: less than 10 times phase on whole games with human decks, on the same computer: drop it. 10 times or more and at most 5% of rulings wrong: worth porting the player layer to,
once the long run shows that more games help. More wrong rulings: list them and ask.

## Results


## Verdict


## Next


## Sources

