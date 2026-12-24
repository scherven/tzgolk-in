---
id: 2026-12-23-mtg-reading-games
title: Reading whole games on the combined Antikythera version, before the long run
area: mtg
kind: probe
status: done
started: 2026-12-23 20:40
ended: 2026-12-23 21:45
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
Read by the main session: deals 1000, 1001, 1003, 1006 (beginning), 1009 and 1011 (first half) of fq-l3 against itself, 1001 of `old`.
Counted with `code/blind.rs` over 2,000 games of each net against itself (fq-l3 update 30, since 40 was no longer there; deals from
600000; `results/counts-*.jsonl`: per game, and the share of games).

No rule of the game was seen broken, no hidden card shown, no option missing, and no advice of the floor was false.

| what | fq-l3 | old | judged |
|---|---|---|---|
| a yes or no, a mode, top or bottom, asked while a card resolves, without naming the card that asks | 1.03 a game, 55% of games | 1.02, 53% | (b): mended |
| an opposing spell or ability aimed at one of several cards, and the net may answer: the target isn't in the inputs | 0.41, 25% | 0.25, 19% | (b): mended |
| the order of several own triggers: numbers only, not whose they are | 0.96, 40% | 0.85, 38% | (b): mended |
| someone wears an Aura or Equipment and it isn't shown who | 14 decisions, in 28% of games | 14, 29% | power and toughness contain it, and an option that names the creature says it has one: later |
| menace, defender, indestructible aren't among the creature bytes | 9 decisions, 24% | 6, 23% | the card's name says it, and the combat bytes at attacks and blocks: later |
| more than 12 creatures on a side: the rest are only names | 0.6 decisions, 1% | 0.4, 1% | later |
| equal cards as separate options (two Islands) | 10.8 decisions | 9.6 | same result whichever is taken: harmless |
| asked again with nothing changed but the step | 10.5 of 122 decisions | 7.1 of 109 | the choice to wait is real: harmless |
| acts in its own upkeep or draw step | 1.6 of 20 acts | 2.8 of 21 | bad play that the floor already advises against; whether training removes it: watch it in the run |

The first three were mended on branch switch/see (`View::beyond`): the card that asks and what it is about, what the opponent's
spell nearest the top of the stack is aimed at, and the card behind each trigger. They go into input places that were always 0
(sparse slot 12, bytes 442 to 447, the card bytes of the trigger options), so the net's shape is the same. Only seats in mode FLOOR
get them; nets of the older modes see what they saw. phase's inputs don't have them, so the comparison with phase leaves them out.


## Verdict
Three things a player at the table knows were missing from the net's inputs, each often enough by the rule set before; all
three are mended on switch/see. Nothing else read or counted is worth a change before the long run. Not known: whether the net
plays better for it, which only training shows. Checked so far: `tests/beyond.rs` against the engine's own state (150 games),
60 games each of `check leaks` and `check replay`, and 600 bot games equal in every count to those without the change (switch/one).
The player's whole test suite passes, those that need the card data included: 220 tests, 0 failed, 0 skipped.


## Next
Attachments, the other keywords and a 13th creature need more inputs than there are free places: worth it only with the next change
of the net's shape.

switch/see (b6f5bc6) goes into the version for the long run together with the payment fix. In arenas on phase the
net doesn't get these inputs, so its result against phase's AI there may come out a little too low.


## Sources

