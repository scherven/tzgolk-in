---
id: 2026-12-22-mtg-floor-target-and-land-search
title: Two candidate pieces of advice measured before writing: dominated targets, and finding a land when stuck
area: mtg
kind: probe
status: done
started: 2026-12-22 22:15
ended: 2026-12-22 22:20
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
20,000 games, both seats together (`results/measure.txt`). "With" and "against" are the mean of result minus V (win +2, loss -2).

| rule | comes up, a game | net goes against it, a game | with | against | with minus against | 2 s.e. |
|---|---|---|---|---|---|---|
| target the biggest | 0.415 | 0.122 (29%) | +0.07 | -0.11 | +0.18 | 0.07 |
| target one that isn't dominated | 0.307 | 0.069 (23%) | +0.06 | -0.18 | +0.25 | 0.09 |
| biggest among those not dominated | 0.415 | 0.130 (31%) | +0.08 | -0.11 | +0.19 | 0.07 |
| find a land: use the card, against anything else | 2.61 | 1.74 (66%) | +0.04 | +0.07 | -0.04 | 0.03 |
| find a land: use the card, against passing | 1.91 | 1.03 (54%) | +0.04 | +0.05 | -0.01 | 0.03 |
| the same with 4 lands or fewer (added after the first result) | 0.97 | 0.70 (72%) | -0.09 | -0.03 | -0.06 | 0.05 |
| 4 lands or fewer, against passing (added after) | 0.71 | 0.43 (61%) | -0.09 | -0.05 | -0.04 | 0.06 |

A first version of the land-search count matched "scry" inside a field name of the card file and called 286 of 287 cards
finders; its numbers are discarded. The table uses rules text only: 38 cards (listed in the results file).

**Written, 22:35** (`Why::SmallTarget`, weight 1, `floor.rs` `small_targets`). `bot:floor` against a net, 100 deals, seed 88: the same 200 results as the program before any of tonight's advice (facts untouched; the bot doesn't read advice). In 600 floor-mode games of the no-floor net (`results/fires.txt`) it is on some option at 1.02 decisions a game, more than the 0.42 counted, because it also covers targets of triggers; the net took an advised-against target 0.18 times a game. Two collects of the same seed don't give the same games, so no game-by-game comparison of nets was possible.

## Verdict
- **Target the biggest: passes** (0.12 a game against, +0.18 with 2 s.e. 0.07). The narrower "not dominated" has the larger
  difference but comes up against the rule only 0.07 times a game, under the 0.1 bar; the two differences are within noise
  of each other. By the rule: write "biggest" as soft advice.
- **Find a land when stuck: fails.** Using the draw or search card did no better than not using it, and slightly worse
  (-0.04, 2 s.e. 0.03), also with four lands or fewer. Not written.

Limits: not a controlled test (the net chose). Target decisions where all options are the opponent's creatures include
effects that aren't removal (tap, bounce, -X/-X); size is power plus toughness, without counters' origin or auras. The
land-search test reads 38 cards by text; most are creatures or spells that cost a turn's mana, so "use it" often means not
developing the board, which may be why it doesn't pay.

## Next
- Write "biggest target" as soft advice in the floor (weight 1), with a counter of how often it fires.
- Land search: nothing. If it comes back, look only at cheap cards (mana value 2 or less).

## Sources
- `mtg/data.nosync/lab/sp-steps80` (games and `tok.*`), `lab/credit/crit-q` (V); `mtg/research/bridge2/EXTRAS.md` (columns).
