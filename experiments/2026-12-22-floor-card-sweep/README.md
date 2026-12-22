---
id: 2026-12-22-floor-card-sweep
title: mtg floor over the cards of 36 sets (what else does it strike wrongly?)
area: mtg
kind: audit
status: done
started: 2026-12-22
ended: 2026-12-22 12:40
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-review-probes, 2026-12-22-mtg-floor-ablation]
---

## Question

The user: "these are only incorrect strikes that you found with fdn cards,
right? can you look at other sets / other cards and see if there are any other
things it does wrong?"

## Setup

Cards: all names in mtg/data.nosync/human/*-gih.json (36 sets and the Powered
Cube, 10,434 names). `mtg-play sweep` (mtg/ai/src/sweep.rs):
- `cards`: each card held in hand through a scripted pair of turns, then cast
  and played on with; each decision about it judged by the floor. For "does
  nothing" and "harmful", the engine state is compared before and after.
- `combat`: each permanent on either side of a small fight; the floor's claims
  (lethal, survive, swing back) checked by the engine playing every block.
Faults are then sorted by cause, not by card.

## Decision rule

A strike is a fault if (a) the engine refutes the claim (state changed beyond
the cost; a kill that is survived), or (b) a competent player would sometimes
make the struck play in that very position, by reading the card. A card struck
everywhere it is offered is a suspect, not yet a fault. Fix a cause when the
fix is general (no card names) and no control puzzle breaks.

## Results

Cards in shuffled order. Old floor (82cc8f0): 3,624 of 10,434 cards (360 have
parts the engine doesn't support, left out), 2,249 in small fights. Changed
floor: see "All cards" below.

Cards struck in every position they were offered in, and combat claims the
engine refuted, same cards both times (1,589 cards; 1,010 in fights;
`results/same-1589-*.txt`):

| | old | changed |
|---|---|---|
| "does nothing" | 24 | 11 |
| "harmful" | 11 | 10 |
| saying no to an offer struck | 43 | 4 |
| lethal claims refuted, of 263 | 0 | 0 |
| survive claims refuted (cards) | 1 | 1 |
| swing-back claims refuted (cards) | 50 | 18 |

Causes, and what was changed (`floor.rs`, `combat.rs`; no card names):
1. "Does nothing" compared a short list of things. Missed: mana made (Dark
   Ritual), Class levels, Plot, cards playable from exile, "the next spell you
   cast". Now the whole engine state is compared, less costs and bookkeeping.
2. "Harmful" struck trades (Armageddon, sacrifice for value, flicker, tutor to
   the top). Now a plain loss, or a trade of more than 3 points outside a fight.
3. Saying no to an offer was struck though yes costs mana, cards or counters
   (Weakstone's Subjugation, Kroxa and Kunoros). Now such offers are open.
4. Spells with a land on the back (Boggart Trawler) were forced down as lands.
   Now only cards whose front is a land are.
5. Combat: poison counted as damage to life (Glistener Elf); life gained by
   lifelink and attack triggers left out of the swing back. Now not claimed.
6. A cast whose every target hurts the seat could not be cancelled (Fleeting
   Flight with only their creatures out). Now it can.
7. A forced win rested on one sampled world; now three more must agree.
8. Unused mana (from reading, no failing puzzle): only a permanent that adds to
   the board makes passing wrong.

F15 to F21 in `mtg/puzzles/floor.json` (`code/more_puzzles.py`): old floor 0/7,
changed 7/7. All: floor 21/21, easy 20/20, medium 16/20, hard 15/20, open 6/6,
the last four as before; the six controls behave as before.

What is left, read one by one: the "does nothing" ones really do nothing in the
scripted position (meld without the other half, no Gates), except perhaps Taii
Wakeen; "harmful" are sacrifices for little (Cartel Aristocrat with no fight
on). Refuted swing-backs left are mostly planeswalkers, where the script sends
the attack at the walker, and creatures that must attack or are creatures only
on some turns (Iron Golem, Midnight Mangler, Haunted Hellride).

**All cards, last floor.** 10,421 of 10,434 cards (1,019 have parts the engine
doesn't support, left out). Struck or advised against in every position offered
(`results/final-struck.txt`): does nothing 66 plays, harmful 58 (advice), saying
yes 15, saying no 15. All 66 were read. 64 truly do nothing there (no counters,
no Gates, nothing to untap). Two were wrong and are fixed (ff149f7): Wolverine's
regeneration (now advice outside a fight) and Sleep-Cursed Faerie untapping, which takes a
stun counter off. The harmful ones are advice since 0d30044 and weren't re-read.

Fights, with fact and advice told apart: 7,418 permanents,
2,192 lethal and 22,262 survive claims, 18 refuted, every one advice. Facts refuted on the way,
all fixed, none left when those cards were run again:
- The Mindskinner, Meandering Towershell: attackers whose own text changes the
  fight. Certainty now asks for no such text on either side (24127b5).
- Red Hulk, Zalto, Maestros Diabolist, Clattering Skeletons, Munitions
  Enthusiast, Pugnacious Pugilist: the "loses" check assumed their controller
  makes the choice that kills. Now every choice of theirs has to.

Engine fault seen on the way, not fixed: Syr Ginger, the Meal Ender (WOE)
gives no life for "its power" when sacrificed.

## Verdict

Yes, it did more things wrong, and most had general causes, now fixed without
naming a card. No false ban is known. Limits: scripted positions only; a card
that needs a partner on the board is hardly tested.

## Next

Rerun `mtg-play sweep` when a set is added or the comparison in `floor.rs`
changes. Syr Ginger's life gain goes to the engine queue.

## Sources

Sweep files in the session's scratchpad (57 MB, not kept); cards from
`mtg/data.nosync/human/*-gih.json`; commits 21cae3b, 0d30044, 24127b5, ff149f7, 7311d7b.
