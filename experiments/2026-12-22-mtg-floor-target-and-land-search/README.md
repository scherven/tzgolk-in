---
id: 2026-12-22-mtg-floor-target-and-land-search
title: Two candidate pieces of advice measured before writing: dominated targets, and finding a land when stuck
area: mtg
kind: probe
status: running
started: 2026-12-22 22:15
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-combat-advice, 2026-12-22-mtg-floor-open-measures]
---

## Question
The user, 2026-12-22, proposed "remove your opponent's biggest creature first" and "if you don't have a land in hand (and
missed your land drop), try to play a card that could find one"; asked whether to measure them before writing: "Measure both".
How often does each situation come up in a no-floor net's games, how often does the net go against the rule, and did going
with it do better?

## Setup
- Data: the 20,000 games of `2026-12-22-mtg-credit-estimators` with their `tok.*` arrays; V from `lab/credit/crit-q`.
- Code: `code/measure.py DATA CRIT`. Card texts from `mtg/phase.nosync/client/public/card-data.json`.
- Targets: target decisions where every option aims at a creature the opponent controls, two or more of them. Three rules
  compared: *biggest* (highest power + toughness, the user's wording), *not dominated* (no other target has at least its power,
  toughness, mana value and keywords, and more of one), and *biggest that the other rule allows*.
- Land search: the seat's own turn, empty stack, no land in hand, no land played this turn, and a castable spell or usable
  ability on a card whose text draws, searches the library, looks at the top, scries, surveils or explores. With the rule: the
  net uses one. Against: it passes, or does something else.
- Measure as in `2026-12-22-mtg-floor-combat-advice`: result minus V before the decision (win +2, loss -2), with against against.

## Decision rule
Set before the run. Worth writing as advice if the net goes against it at least 0.1 times a game and going with it did better
by more than 2 standard errors. If "biggest" and "not dominated" both pass, write the one with the larger difference; if they
differ by less than 2 s.e., the narrower one (not dominated), which is wrong less often.

## Results

## Verdict

## Next

## Sources
