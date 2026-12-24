---
id: 2026-12-23-mtg-reading-games
title: Reading whole games on the combined Antikythera version, before the long run
area: mtg
kind: probe
status: running
started: 2026-12-23 20:40
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-23-mtg-floor-parts-test-aky, 2026-12-22-mtg-floor-review-probes, 2026-12-22-mtg-floor-open-measures, 2026-12-22-mtg-engine-switch]
---

## Question
The user, 2026-12-23: "While the land fix is going comb for anything else that might cause problems / be too hard to learn or
wasteful to learn / etc. We've tried to solve this with the floor i guess but one last check with you personally looking at games
would be great."

Earlier attempts counted things that someone had already thought of (`mtg-floor-open-measures`, `mtg-floor-review-probes`).
Nobody had read whole games on the new engine with the net's probabilities beside the options.

## Setup
- Program: switch/one b258adf + engine tzgolk/one 227bb6f5, `code/watch.rs` as an example of mtg/aky. It writes every decision
  with the board, the options, the net's probabilities and value, and what the floor struck, forced or advised against.
- Nets: `fq-l3` update 40 (early, trained on the floor), and `old` (play-steps update 80) if it loads. Decks: the FDN deck file.
- The main session reads the games itself. Whatever looks wrong in them is then counted over many games.

## Decision rule
Set before reading. A finding is worth a change before the long run if it is (a) a fault (illegal, hidden information, wrong
text), at any rate; or (b) a choice taken from the player or invisible to it, or a decision without content, in at least 0.1 cases
a game with a plausible effect on who wins, and mendable without a risk to what has been tested. Everything else is written down
for later. A wish for a new hint is no finding: the user cut hints that are only opinions.

## Results


## Verdict


## Next


## Sources

