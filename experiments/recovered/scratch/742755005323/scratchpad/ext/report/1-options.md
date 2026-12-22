## 1. Options our agents never get

**Combat is nearly all of it.** In heuristic self-play on FDN the list was cut 514 times per 100 games in combat and about 38 times
everywhere else together. Outside combat, only the order of cards kept on top (surveil) comes up in more than 7 games of 100.

50 rooms (600 games) per column. Numbers are cut lists per 100 games ±95%, in brackets the share of games with one.

| Decision | What the list holds | FDN, heuristic | FDN, c08 | DSK, heuristic | KTK, heuristic |
|---|---|---|---|---|---|
| Attack, 3 or more could attack | nobody, each one alone, everybody | **284 ±21** (84%) | **258 ±15** (90%) | **281 ±21** (86%) | **336 ±33** (82%) |
| Block, 2 or more could block | nobody, or one blocker on one attacker; pairs only against menace | **230 ±18** (76%) | **205 ±14** (78%) | **218 ±17** (77%) | **239 ±24** (68%) |
| Surveil 2 or more: which cards stay, and in which order | none, all, each single card, always in one order | 24 ±4 (19%) | 22 ±4 (19%) | 6 ±2 (5%) | 16 ±3 (14%) |
| - of these, whole sets missing (3 or more cards) | | 6 ±2 | 6 ±2 | 0 | 16 ±3 |
| Damage of one attacker among 2 or more blockers | one split: lethal first, in a fixed order | 6 ±2 (6%) | 8 ±2 (7%) | 5 ±2 (4%) | 0 |
| Making two piles | 4 ways to split | 4 ±2 (4%) | 4 ±2 (4%) | 0 | 0 |
| Searching for 2 or more cards | the first 12 matching cards in library order | 3 ±1 (3%) | 1 ±1 (1%) | 0 | 3 ±1 (3%) |
| Paying or discarding several cards at once | the first 12 cards, at most 64 sets | 1 ±1 | 0 | 2 ±1 (2%) | 1 ±1 |
| Order of 5 or more triggers | as they are, or reversed | 0 | 0 | 1 ±1 (1%) | 0 |
| Dividing damage or counters among targets | the even split, or lethal first | 0 | 0 | 0 | 0.3 ±0.5 |

Scry has the same cut as surveil, but it came up only 2 times per 100 games (DSK), always with one card.
Also cut in the code, but not seen in these games: crewing and saddling (smallest crews only, 20 at most), proliferate, moving or removing
counters, keeping creatures within a total power, collecting evidence (16 sets), naming a card (24 names).

**Two things are never asked.** Which lands pay for a spell: the engine taps them. In 712 ±32 casts per 100 FDN games more lands were
untapped than the spell needed and they were not all alike, so that is the most often it can matter. And mana abilities can't be
used except to pay, so a Treasure can't be sacrificed for its own sake.

**Complete lists** (code read, and seen in the games): modes, X, single targets, spells with several targets (one target after the other),
kickers and other extra costs, alternative costs, searches for one card, mulligans and the cards to put back, order of up to 4 triggers,
yes/no choices.

### How often a full player uses what is missing

phase:hard plans its attacks and blocks itself, so its recorded games show the demand (its own self-play, `phase:hard:play=1:hdraft`):

| Chosen by phase, not on our list, per 100 games | FDN (18,000 games) | DSK (10,800) | KTK (10,800) |
|---|---|---|---|
| Attack with some, not all | 132.5 ±2.4 | 132.3 ±3.0 | 93.9 ±3.0 |
| Several blocks, one blocker each | 48.8 ±1.3 | 46.2 ±1.6 | 57.3 ±2.5 |
| Two or more blockers on one attacker | 12.9 ±0.6 | 10.7 ±0.7 | 3.6 ±0.4 |
| **Games with at least one of these** | **66.9% ±0.7** | **66.2% ±0.9** | **51.5% ±0.9** |

The short list has shaped c08. When 3 or more creatures could attack, this is what each player did:

| | nobody | one | some | everybody | Attacks |
|---|---|---|---|---|---|
| heuristic, FDN | 19% ±2 | 30% ±3 | 2% ±1 | 49% ±3 | 1,652 |
| **c08, FDN** | 5% ±1 | 12% ±2 | 1% ±0 | **82% ±2** | 1,501 |
@PHASETRACE@
("Some" in our rows is "everybody who is able to".) So c08 learned to attack with everybody. That habit belongs to the cut-down game and
has to be unlearned once full combat is in.

### What the net can't tell apart

These options are on the list, but the net gets the same input for two of them, apart from their place in the list and the
heuristic's score (`play.rs:135-151, 499-547`). Per 100 games, same rooms:

| The net can't see | FDN | DSK | KTK |
|---|---|---|---|
| **which attacker a creature would block** | **143 ±10** (73% of games); c08's rooms **227 ±13** (87%) | **161 ±11** (75%) | **207 ±14** (79%) |
| which card an action is about: turning a face-down creature up, opening a Room's door | 2 ±1 | **1,203 ±204** (45%) | **1,627 ±314** (55%) |
| which ability of a card | 51 ±17 (10%) | 2 ±2 | 51 ±22 (6%) |
| the second and later cards of a set | 19 ±4 (17%) | 21 ±5 (14%) | 52 ±7 (37%) |
| the player or the planeswalker as the target of an attack | 16 ±6 (6%) | 2 ±2 | 8 ±6 (2%) |
| what a spell's earlier target was, when it picks the next one | 14 ±3 (13%) | 24 ±4 (20%) | 56 ±8 (32%) |
| (never offered: no free place among the 63 for unnamed options) | 7 ±3 (6%) | 2 ±1 | 9 ±2 (9%) |

The first row is confirmed in c08's own games (2,000 FDN self-play games): 145 ±5 block decisions per 100 games, 30% of all its
block decisions, have such look-alikes. There c08 takes the one the heuristic scores best 80.5% ±1.6 of the time (a blind pick
would give 48%). So on *which attacker to block* it mostly repeats the heuristic.

The new combat steps (commit 8f6bbd0) close this one: every block option carries the attacker's power, toughness, mana value and the outcome
of the fight.

### Two things to know before c08 plays with the new combat steps

1. **c08 stands on the heuristic's score** (action byte 66). With the same score for every option it falls from 0.771 to **0.480 ±0.031** on
   FDN (section 2, Test K). So every new option needs that score, on the usual scale. The new steps do this right: the heuristic adds up its
   scores per creature, so a step's score equals what c08 saw for that creature alone.
2. **The score argues against gang blocks.** It judges each blocker alone: -2 for a creature that would die without killing the attacker, even
   when two of them together kill it. @GANG@ A net that leans on the score will seldom try a gang block, so it can't learn their worth.
   Cheapest cure: score a further blocker by what the whole group does (the fight outcome is already computed for the new inputs), or hide
   the score in part of the training games.

The block options' new names are handled: an id of the kind "block" named the blocker and now names the attacker, and `combat_start.py`
averages those rows. That is needed: on 14,504 of c08's own block decisions, options named after another card change its choice in 20.4% ±0.7
of cases (KL 0.68), options with an average name in 14.8% ±0.6 (KL 0.37).

### Where to add them

- No change to phase is needed. The contract's list is a public field (phase `ai_support/context.rs:44-49`) and, outside combat, the only thing an
  answer is checked against (`contains_action`, `context.rs:176-208`). The engine still validates the answer when it is applied.
  So extra options can be appended in our code: `mtg/ai/src/play.rs:618` (`issue`) and `mtg/room/src/game.rs:236`, in both.
- Attacks and blocks don't even need that: any legal set is accepted.
- **Add the damage splits together with the double blocks.** Today a multi-block means menace, 6 times per 100 games. phase makes about 13
  double blocks per 100 games on top, and then the attacker's one fixed split decides who dies. Enough: lethal first in every order of the
  blockers (at most 6 for three), and all damage on each one.
- Surveil and scry: all subsets up to 4 cards (16), in every order up to 3 cards (16 in all).
- The same line cures phase's stuck games on KTK. From 4 cards on its AI keeps the better half, that set is not on the list, and the
  game ends "chose nothing" (all 765 of them with Taigam's Scheming, surveil 5).
- For DSK and KTK, `primary()` (`play.rs:298-313`) should also return the card of TurnFaceUp, UnlockRoomDoor, crew and saddle.
- The rest can wait.
- State at 20:30: combat steps are committed; damage splits, "which ability", earlier targets and features of whole card sets are being added.
  **Still open: surveil sets and orders, the card of face-down and Room actions, and the score of gang blocks.**

### What it means for every result in this report

c08, gae08, the drafter's label games and the heuristic were all trained or tested in this cut-down game. So:
- "What transfers to a new set" below means transfer of play **in the cut-down game**. It can change with full combat.
- c08 against phase:hard also measures this handicap: phase uses the missing options in two of three games, c08 can't.

