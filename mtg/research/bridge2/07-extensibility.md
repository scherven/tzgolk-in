# 07. How extensible is the pipeline?

2026-12-21. ± and [ ] are 95% intervals. The rules in the appendix were written before each run.

## Short answer

**The code runs on almost any set today. The nets are each tied to one card list, but nothing in their design stands in the way of one net for
all sets.** It takes a few repairs (written since, not compiled yet: record `2026-12-21-mtg-multi-set-repairs`), a text encoder that stays alive,
and games of several sets in every iteration.

| Part | On a new set today | To make it good there |
|---|---|---|
| Rules engine | 172 of 179 sets load. DSK and KTK: 14,400 games with our heuristic, none stuck. Pauper Cube: 440 of 450 cards | - |
| Play net | c08, carried to DSK by card name, wins **0.669 ±0.029** against the heuristic bot (0.771 ±0.026 at home on FDN) | from scratch, FDN took 17 minutes of PC time to reach 0.69 and about 7.5 hours for full strength |
| Drafter | _(queued)_ | 41 minutes on the PC |
| Scorer | doesn't carry over: card values don't follow from rules text | free, fitted on the play net's own training games |

The findings that matter most now:

1. **The cut option list is a combat problem.** 514 of 552 cut lists per 100 FDN games are attacks and blocks (section 1). Next come surveil (24), damage
   splits (6) and piles (4). phase uses attacks or blocks that we never get in 67% of its FDN games.
2. **c08 stands on the heuristic's score of each option.** With the same score everywhere it falls to 0.480 ±0.031 on FDN and 0.411 ±0.031 on DSK
   (section 2). Every new kind of option needs a sensible score, or the net has to learn to do without.
3. **The text path dies during training.** In c08 2 of 256 units per card are active, in the drafter 0.6 (section 7). FDN strength doesn't suffer, but
   text is the only thing a net knows about a card it never saw.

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
_(Queued: still waiting in the shared lanes.)_
("Some" in our rows is "everybody who is able to".)

**First look at the stepwise run** (`play-steps`, started from c08 at 20:18; 150 self-play games per net, my own sample with the run's binary):

| 3 or more could attack: sent | nobody | one | some | everybody | Attacks |
|---|---|---|---|---|---|
| starting net (c08, asked creature by creature) | 12% ±3 | 19% ±3 | **36% ±4** | 32% ±4 | 571 |
| iteration 10 | 8% ±3 | 13% ±3 | **33% ±4** | 46% ±4 | 482 |

So most of the all-out attacks came from the list, not from a fixed habit: asked creature by creature, the same net keeps some at home at once.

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
2. **The score is wrong for gang blocks, but the run explores them anyway.** The score judges each blocker alone: -2 for a creature that would
   die without killing the attacker, even when two of them together kill it. In the stepwise run's own games (150 per net), of the second
   blockers that complete a kill **72%** (start) and 68% (iteration 10) have a score below 0. The nets still take 23% ±6 and 32% ±9 of
   those. They make 47 and 35 killing gang blocks per 100 games, so there is enough to learn from. Not urgent. A cleaner score would judge a
   further blocker by what the group does (the fight's outcome is already computed for the new inputs). _(queued)_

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
  Surveil and scry sets and the card of face-down and Room actions are written as `patches/multi-set-repairs.patch` (not compiled yet).
  **Still open: the score of gang blocks.**

### What it means for every result in this report

c08, gae08, the drafter's label games and the heuristic were all trained or tested in this cut-down game. So:
- "What transfers to a new set" below means transfer of play **in the cut-down game**. It can change with full combat.
- c08 against phase:hard also measures this handicap: phase uses the missing options in two of three games, c08 can't.

## 2. The play net on a set it never saw

**About 60% of c08's edge moves to DSK for free, and most of that is general play, not card knowledge.** c08 was trained on FDN only. Its net was
carried to DSK by card name with `mtg/tools/net_to_set.py`: shared cards keep their rows, new cards get the average row, and every card
still has its rules text. FDN and DSK share only the basic lands, so all DSK cards count as new.

800 games per row (400 deals, each played from both sides), both players with decks drafted by the heuristic, against the heuristic bot:

| Net | on FDN (home) | on DSK (carried) | on KTK (carried) |
|---|---|---|---|
| c08 | **0.771 ±0.026** | **0.669 ±0.029** | _(queued)_ |
| - every card treated as new: average row, own text | 0.745 ±0.027 | (same as above) | |
| - every card treated as new: zero row, own text | _(queued)_ | 0.672 ±0.028 | |
| - own rows, no text | 0.749 ±0.027 | | |
| - no card knowledge at all: average row, average text | 0.676 ±0.027 | 0.626 ±0.029 | _(queued)_ |
| - no heuristic score (Test K) | **0.480 ±0.031** | **0.411 ±0.031** | |
| c08 against gae08, the net PPO started from | _(queued)_ | 0.544 ±0.028 | |

**All of this was measured in the cut-down game of section 1** (attack with nobody, one or everybody; one blocker on one attacker). It says how
c08's play in that game transfers, not what transfers in full Magic.

- **Test A: middle band** (0.55 to 0.70). Start new sets from the carried net and train a text path that can stand alone.
- **Where the 0.10 between home and away goes** (paired by deal): half of it, 0.051 [0.012, 0.091], also hits the net that knows no cards, so
  it isn't about card knowledge; 0.026 [0.000, 0.052] is the missing rows; 0.026 [-0.017, 0.068] is text that helps less on DSK.
- **Test B: the per-card rows matter little.** Treating every FDN card as new costs c08 0.026 ±0.026 at home. That is within the 0.03 of the rule, but
  only just (the interval reaches 0.052). Rows and text know the same things: without either one it loses about 0.025, without both 0.095 ±0.030.
- **Test C: general play was learned.** On DSK the carried c08 beats the carried gae08 with 0.544 ±0.028 (above 0.50). At home it was 0.612.
- **What it is worth for one set: little.** 0.67 is what a play net trained from scratch reaches after 35 to 40 iterations of 1,000 games on FDN
  (mac-play-dense), 17 minutes on the PC. For many sets and for cubes it is the difference between a net and no net.

### Test K: c08 stands on the heuristic's score

One input of every option is the heuristic's own score for it (action byte 66, `play.rs:499-547`). With the average score in its place, c08 loses
0.291 ±0.035 on FDN and 0.258 ±0.035 on DSK, and is no longer better than the heuristic. Blocks suffer most (same choice as before, 12,000 FDN decisions):

| | All | Priority | Attack | Block | Mulligan | Target |
|---|---|---|---|---|---|---|
| c08 without the score chooses the same | 0.79 ±0.01 | 0.80 ±0.01 | 0.72 ±0.02 | **0.60 ±0.04** | 0.99 ±0.01 | 0.88 ±0.02 |
| c08 chooses what the heuristic scores best | 0.47 ±0.01 | 0.40 ±0.01 | 0.73 ±0.02 | 0.65 ±0.04 | 0.93 ±0.03 | 0.43 ±0.03 |

So c08 isn't a copy of the heuristic (they agree on 47% of the choices), but it reads the board through it. The blind spot of section 1 explains
little: decisions where only the score tells two options apart are 30% of the blocks and carry 22% of the change there, 4% overall (79,551 decisions).
By the rule (0.55 or less): every new option needs a score, or the next net trains without that input. Taking an input from a trained net is a harsh test; _(queued)_
To repeat this for any later net: `net_to_set.py --to set:FDN --no-score`, then an arena against the original.

## 3. The drafter on a set it never saw

_(Queued: still waiting in the shared lanes.)_

`net_to_set.py` carries the drafter the same way. 150 rooms per row, four carried drafters against four heuristic drafters, all games played by
the heuristic, so only the cards picked differ:

| Drafter on DSK | Games won |
|---|---|
| i03080 (final FDN drafter), carried | _(queued)_ |
| the same without any card knowledge | _(queued)_ |
| whole agent carried (drafter and play net) against heuristic drafters and players | _(queued)_ |
| for comparison, i03080 at home on FDN | 0.699 ±0.010 (BRIDGE_FINAL_REPORT) |

**On FDN its picks lean on the per-card rows, unlike the play net's.** Share of 18,720 recorded FDN picks where the changed net takes the same card
as i03080 (the pretrained human-pick net agrees on 0.444):

| i03080 with | All picks | First five picks of a pack |
|---|---|---|
| average row for every card, own text | 0.591 ±0.007 | 0.685 |
| zero row for every card, own text | 0.585 ±0.007 | 0.683 |
| own rows, no text | 0.672 ±0.007 | 0.700 |
| no card knowledge | 0.447 ±0.007 | 0.399 |

Its text encoder is nearly dead: 0.6 of 256 units active per card, 171 of 287 cards with none (section 7).
**Per-card rows can't be guessed from rules text either.** Predicting a left-out card's rows from its text explains 1-8% of their variance (play net
1-7%, pick net 2-11%).

_(Queued: still waiting in the shared lanes.)_

## 4. What is tied to one set

Line numbers are for commit 861abe9. Effort: S = under 2 hours, M = up to a day, L = several days.

### Stops a new set, or breaks it silently

| Where | What is tied | What happens on a new set | Fix, effort |
|---|---|---|---|
| `selfplay/src/nn.rs:380-394, 421, 467` | a net file names its set and has one row per card id | refused: "a net for mtg-play:set:FDN, this build is …" | done: `mtg/tools/net_to_set.py` carries a net by card name |
| `selfplay/train/ppo.py:363, 629, 678` (`--init`) | the sizes are checked, the set's name is not | **FDN and DSK both have 287 ids, so an FDN net loads into a DSK run without a word, with every card's rows on the wrong card** (checked). KTK is refused by size | done: commit 4c2e445 |
| `mtg/room/src/vocab.rs:48, 96-100` | a card listed as "A // B" is looked up by the name in play, "A" | **the play net sees an unknown card.** 23 DSK cards (all its Rooms), 7% of the cards in a DSK pack; 14% in WOE, MID and VOW; 830 cards in 60 of the 179 sets; none in FDN | in the patch |
| `mtg/ai/src/play.rs:298-313` | only 8 kinds of action name their card | turning a face-down creature up, opening a Room, crewing: the net isn't told which card (section 1) | in the patch |
| `mtg/ai/src/play.rs:443, 465-473` | the cards still in the player's library are deduced by name: deck list minus cards seen elsewhere | the deck lists "Unholy Annex // Ritual Chamber", in play it is "Unholy Annex", so a drawn Room still counts as in the library. **Wrong at 9.0% ±1.6 of the decisions on DSK**, 1.6% ±0.6 on FDN (only with Witness Protection, which changes a name), one game of 600 on KTK | in the patch |
| `mtg/room/src/vocab.rs:109` (`card_faces_json`) | the second half of a two-part card is looked up in a table that is empty when the cards come from the export file | the rules text of 23 DSK cards ends after the first half | S, but it changes every net's input on DSK: do it with the new text encoder |
| `mtg/ai/src/ctx.rs:40-42, 82` | one set per process | no batches from several sets | done outside Rust: `mtg/tools/multi_set.py` runs one process per set |
| `mtg/tools/bridge.py:174-175, 292`, `scorer_gen.py:79-87`, `scorer_fit.py:104`, `draft_eval.py:38-49`, `bridge_final.py:66, 121`, `phase0.py:53, 131`, `ablate.py:75`, `draft_ab.py:14-55`, `draft_real_games.py:24-25` | `set:FDN` and `fdn-*` files are written into the scripts | they run FDN whatever you ask for | done for the bridge, label games, scorer fit, draft evaluation, phase0 and ablation (commits ee8d9a2, 34dff9e); the study tools still know FDN only |
| `selfplay/tools/trainctl.py:748, 790` | falls back to FDN when a run has no `MTG_FORMAT` | the dashboard shows FDN card data for another set | done: commit 13bf9c0 |
| `mtg/tools/scorer_fit.py:104, 149` | the allowed deck shapes ("support") are copied from the human deck model | crashes without a 17Lands file. **It also means human data shapes the draft reward today** (`deck_model.rs:33`: 0.1 logit per card outside) | done: limits from our own decks (commit ee8d9a2) |
| `mtg/tools/scorer_gen.py:80` | label decks come from `fdn-pick`, the net trained on human picks | no such net for other sets | done: another set must name its drafters (commit 34dff9e) |
| `mtg/ai/src/play.rs:167`, `selfplay/src/game.rs:183-192`, `records.rs:12` | action ids are 16-bit | they wrap around without an error above 8,183 cards in one list (all 179 sets have 29,688) | M. Not needed below about 28 sets |

### Runs on any set, but plays or drafts worse

| Where | What is tied | Effect | Fix, effort |
|---|---|---|---|
| `mtg/ai/src/deck_model.rs:271`, `mtg/room/src/heuristic.rs:187-212, 221-276` | at most two colours | no three-colour or splash decks: hurts KTK, gold sets and cubes | M |
| `heuristic.rs:221-276`, `mtg/ai/src/build.rs:56` | the heuristic builder and the build net's land phase use basic lands only | dual lands per heuristic deck: 0.00 in FDN and DSK, 0.03 in KTK (8,000 decks each). The scorer's own builder does use them | M |
| `mtg/ai/src/play.rs:200-207, 330` | untapped mana by colour counts basic land types only | a dual land looks colourless to the net | S |
| `play.rs:71, 74`, `vocab.rs:19-24` | 8 creature keywords, 14 card keywords, 12 creatures a side in the dense view | new mechanics reach the net only through the card's rules text | M, per set |
| `play.rs:398` | the kind of decision is hashed into 32 inputs | 15 inputs are shared among the 45 kinds we met. The worst pair is surveil and discard: choosing a card means "keep it" in one and "throw it away" in the other (67 and 42 per 100 FDN games) | S |
| `heuristic.rs:147-172, 298` | hand-written card values and play rules | they run on every set, and the nets read them (action byte 66, see Test K). On FDN the card values reach a correlation of 0.31 with human win rates (HEURISTIC_REPORT); other sets weren't measured | leave |
| `deck_model.rs:92, 188` | the scorer weighs cards by name; an unknown card counts 0 | needs a refit per set | see section 6 |
| `mtg/ai/src/ctx.rs:58-77` | the set's own row in the card table | **dead in c08:** no unit of the text encoder reacts to it, so it can't tell sets apart | give it to runs on several sets only |

### Fixed by design, no obstacle for sets or cubes

40-card decks (`format.rs:240`, `cli.rs:244`, `build.rs:210`, `deck_model.rs:28-30`), three packs (`format.rs:140, 191`), pods of 8
(`draft.rs:119`), two players per game (`play.rs:262, 948`), basics without Wastes (`vocab.rs:16`). Constructed formats or
multiplayer would need all of these.

Already free of any set: the rules-text table (one append-only list of 5,086 tokens from phase's whole card database), the dense
observation, the action features, the positional actions, the critic of the bridge run (it reads no card ids), the room, the runner
and the trainer.

### The repairs

Written on the evening of the same day; the rows above say where. The Rust part is `patches/multi-set-repairs.patch`: 10 files, applies to the
main tree at 639e6a2, **not compiled and not tested yet**. The record `experiments/2026-12-21-mtg-multi-set-repairs` has the rules, the checks
and what was left out.

**Correction.** Until 22:45 this report said that a player's own face-down cards are unknown to its net (1.3% of cards seen). That was wrong. phase shows
players the names of their own face-down cards, and the inputs use them. On stored KTK games 10 cards in play per 100 decisions have no
name on the player's own side and 35 on the opponent's (73,401 decisions). The 1.3% came from room files, which leave such names empty.
Only the card on the *action* "turn face up" was missing.

## 5. Which sets and cubes run today

**172 of the 179 sets in phase's draft pools load.** The other 7 fail because the ban list empties one of their pack sheets
(2X2, BBD, CLB, CMM, CMR, CNS, UNF). A card is banned when phase can't read one of its rules clauses.

| Share of an average pack that phase supports | Sets | | Years | Sets | Average share |
|---|---|---|---|---|---|
| 0.99 or more | 5 | | 1993-2002 | 43 | 0.891 |
| 0.97 or more | 28 | | 2003-2013 | 45 | 0.950 |
| 0.95 or more | 67 | | 2014-2019 | 36 | 0.958 |
| 0.90 or more | 133 | | 2020 and later | 55 | 0.941 |

| Set | Cards banned | Share | | Set | Cards banned | Share |
|---|---|---|---|---|---|---|
| FDN | 0 | 1.000 | | BLB | 15 | 0.950 |
| DSK | 4 | 0.992 | | WOE | 25 | 0.948 |
| M10 | 11 | 0.991 | | ISD | 23 | 0.938 |
| M11 | 12 | 0.986 | | KTK | 22 | 0.931 |
| RTR | 21 | 0.965 | | MKM | 39 | 0.918 |
| ROE | 13 | 0.961 | | KHM | 43 | 0.900 |

`mtg/SET_COVERAGE.md` is out of date (it still lists 9 missing FDN cards).

### Games on DSK and KTK, against FDN

7,200 recorded room games per row (600 rooms), already on disk, so no new run was needed. Test E: **DSK and KTK pass with our players.**

| Players | Set | Unfinished games | Refused actions per 100 games | Games with one | ms per game | Slowest 1% | Choices per game |
|---|---|---|---|---|---|---|---|
| heuristic | FDN | 4 (too many objects) | 50.9 ±8.7 | 2.7% ±0.4 | 237 ±3 | 743 | 68.0 ±0.6 |
| heuristic | DSK | 0 | 43.7 ±4.5 | **10.0% ±0.7** | 238 ±3 | 566 | 81.5 ±1.0 |
| heuristic | KTK | 0 | 3.2 ±3.1 | 0.1% | 241 ±3 | 697 | 93.2 ±1.4 |
| phase:hard | FDN | 19 (too many objects) | 0 | 0 | 2,150 ±58 | 10,259 | 98.6 |
| phase:hard | DSK | 0 | 0 | 0 | 2,480 ±86 | 14,793 | 105 |
| phase:hard | KTK | **516 stuck (7.2%)** | 0 | 0 | 2,750 ±64 | 12,482 | 97.5 |

- Refused actions are retried with another choice, so they cost no games. On DSK they come from few cards: Fear of Exposure, Fear of Isolation, Rooms.
- phase's own AI stops at Taigam's Scheming (surveil 5) on KTK. Section 1 has the cause and the cure. Until then it is no fair opponent there.

### Other sets, 50 heuristic rooms each

_(Queued: still waiting in the shared lanes.)_

**Cubes.** The Pauper Cube loads: 440 of its 450 cards can be drafted. For a powered cube, 36 of 40 well-known cards are supported,
with all of the power nine. Missing: Oath of Druids, Channel, Emrakul the Aeons Torn, Time Vault. There is no powered cube list on
disk yet, so no powered room was run. What a cube still needs is in section 4: dual lands' colours, more than two colours, two-part names.

## 6. Sets without human data

Human data can be left out without loss. What 17Lands gave FDN, and what replaces it:

| Used in the bridge run | How much it was worth | Any other set |
|---|---|---|
| Pick net pretrained on human picks (start of the drafter) | nothing measurable: 0.670 in the pod against 0.666 for the heuristic drafter (±0.017 each, BRIDGE_FINAL_REPORT) | start from the heuristic, or from a carried drafter |
| Card weights from human games (scorer) | on our own games it predicts 0.005 nats per game better than a coin (89,496 held-out games). A scorer fitted on our own games: 0.041. On the current decks the human one is worse than a coin (-0.008) | fit on own games |
| Human decks (bank for the first play nets) | not isolated | heuristic drafts: they run on every set that loads |
| Allowed deck shapes (`scorer_fit.py:104`) | not isolated | fixed limits, or taken from own decks |

**How many games a new scorer needs** (from the fit reports of the bridge run, FDN; gain over a coin in nats per game, held out):

| Games to fit | First decks (89,496 test games) | Mixed decks (255,729) | Late decks (51,178) |
|---|---|---|---|
| 26,000 | - | - | 0.0199 |
| 51,000 - 77,000 | 0.0398 | 0.0386 | 0.0216 |
| 153,000 | - | - | 0.0240 |
| 243,000 | 0.0409 | 0.0414 | - |
| 767,000 - 818,000 | 0.0415 | 0.0418 | - |

About 65,000 games give 92-96% of what 800,000 give on fresh decks: 28 minutes on the PC (39 games/s). Report 02 finds the same (100,000 are
enough) and shows that the play layer's own training games can serve as these labels. Then a new set's scorer costs nothing extra.

**Card values don't carry over from rules text.** The earlier leave-one-set-out test (HEURISTIC_REPORT, `report-loso.log`): a text model
fitted on two or three sets ranks an unseen set's cards with a correlation of 0.02 to 0.33 to human win rates (DSK 0.05 to 0.09, each ±0.12).
The bridge scorer, fitted on FDN's own games, reaches 0.52. So: a scorer per set, fitted on that set's games.

**DSK is a hard second set to judge.** Our own games' card values agree with human win rates at only 0.10-0.13 on DSK, against 0.49-0.61 on KTK.
Take KTK or M10 along, so that a bad DSK result can be read.

## 7. The smallest change that makes one net serve every set

**Keep the architecture. Change three things: one card list for all training sets, a text encoder that stays alive, and games of several sets in
every iteration.** No new action space and no new game code are needed.

| Part | Choice | State |
|---|---|---|
| Action space | keep card × kind ids, but over one list for all training sets. An option's features already carry its kind and its card's text, so a net without per-card rows needs nothing else | done outside Rust (`multi_set.py`), up to 8,183 cards |
| Card vectors | rules text for every card, plus an optional row per card that is hidden in part of the training games | `model.py`: about 10 lines |
| Text encoder | one that can't die | `model.py` and `nn.rs`: one line each, or `distil.py bake` |
| Batches | every iteration has games of every set | done (`multi_set.py`) |

A purely positional action space (ids that name no card) would also work, but it changes the records, the runner, the trainer and the
search, and gains nothing below 8,183 cards. If the list gets longer, 32-bit action ids are cheaper.

### Why the text encoder has to change first

ReLU units die during PPO and don't come back. Of 256 units, on the FDN card table:

| Net | Units active per card | Cards with none | Units used by any card |
|---|---|---|---|
| play, iteration 0 (gae08) | 12.2 | 1 of 287 | 234 |
| play, 400 | 5.1 | 7 | 183 |
| play, 1060 | 3.0 | 28 | 148 |
| **play, 1960 (c08)** | **2.2** | **43** | 123 |
| draft, 0 | 131.2 | 0 | 256 |
| draft, 20 | 1.1 | 148 | 111 |
| **draft, 3080 (final)** | **0.6** | **171** | 88 |

A card with no active unit is the same card to the text path as any other such card. The drafter lost its text path in the first 20 iterations.

### Does a net need per-card rows? (Tests F, G and L)

_(Queued: still waiting in the shared lanes.)_

### How many sets before text can carry an unseen one

Share of an unseen set's rules-text tokens that occur on 20 or more cards of the training sets (5 random draws of K sets):

| Unseen set | K = 1 | 2 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|---|
| DSK | 0.49 | 0.64 | 0.72 | 0.79 | 0.85 | 0.88 |
| KTK | 0.55 | 0.68 | 0.77 | 0.85 | 0.90 | 0.94 |
| M10 | 0.57 | 0.69 | 0.79 | 0.85 | 0.90 | 0.94 |

With one training set half of a new set's words have hardly been seen. At 8 to 16 sets it is 15-20%. That is where one net for unseen sets becomes plausible.

### Steps

| Step | What | Effort | Gate |
|---|---|---|---|
| 0. Repairs before any second set | both halves' names in `vocab.rs` and a library deduced by card; `--init` compares the set's name; a `--set` option in the tools; deck-shape limits from our own decks; all surveil sets | written; to compile and check, about 3 hours of machine time | FDN nets play as before (same bytes); no unknown card in the player's own hand on DSK (today 1.21% ±0.26); 50 KTK rooms with phase and no stuck game |
| 1. A text path that stands alone | the encoder and the way of hiding rows that the students above pick | 2-3 hours | FDN arena against the same recipe with today's encoder: not worse than 0.48; at least 100 units in use after 400 iterations |
| 2. Three sets in one run | FDN + DSK + KTK (or M10), a third of the games each, through `multi_set.py`; on the PC it needs a `.cmd` wrapper (untested) | half a day | log-probs of the wide net equal the single-set net's (1e-3); at equal FDN games no more than 0.02 behind on FDN |
| 3. Leave one set out | about 8 sets, one held out; one night on the PC | 1 day | 0.70 or more against the heuristic bot on the held-out set (c08 today: 0.67) |
| 4. Scorer and drafter per set | see below | 1.2 hours of PC time per set | carried or fresh drafter above 0.60 against heuristic drafters |
| 5. Cubes | dual lands' colours, three colours and splashes, cube lists | 1-2 days | 50 rooms without a crash; decks with fixing |
| 6. Longer lists | 32-bit action ids, logits for legal actions only in the trainer | half a day | only above 8,183 cards, or if a step gets slow (below) |

_(Queued: still waiting in the shared lanes.)_

### Build and draft

- **Scorer: one per set, for free.** It weighs cards by name, and card values don't follow from text (section 6). Fit it on the play net's own
  training games (report 02), then every set in the play run has one as a by-product.
- **Drafter: cheap per set.** 400 iterations take about 41 minutes on the PC. A per-set drafter is the simple choice for now.
  One drafter for all sets needs the scorer's card weights as an input. _(queued)_
- **Build:** no trained build net exists; decks come from the scorer's own builder. It works on any set that has a scorer, with two colours at most.
- So the play net is the part where one net for all sets pays: it needs about a million games per set to finish (7.5 hours on the PC), and it is
  the only part that has to work on a set or cube nobody trained on.

## 8. What looked wrong

Verified in the code or in the data; the first six affect results or the next run.

1. **c08 depends on the heuristic's score.** Without it c08 is no better than the heuristic on FDN and loses to it on DSK (section 2).
2. **The text encoder dies** in both the play and the draft run (section 7).
3. **`ppo.py --init` loaded an FDN net into a DSK run without a warning** (both have 287 ids), with every card's rows on the wrong card. Mended
   in commit 4c2e445.
4. **Two-part names are unknown to the play net.** A card listed as "A // B" is looked up as "A" in play and not found (`vocab.rs:48, 96-100`): 7% of
   the cards in a DSK pack, 14% in WOE, MID and VOW.
5. **Human data still shapes the draft reward.** Until commit ee8d9a2 `scorer_fit.py:104, 149` copied the allowed deck shapes (creatures 10-19, cheap spells 6-15, lands 16-17, ...)
   from the human deck model into every scorer, and the label decks and the drafter started from a net trained on human picks. The rule is
   "human data is a yardstick only".
6. **phase's AI gets stuck on KTK** in 7.2% of its games, always at Taigam's Scheming (section 1).
7. **On DSK the net's idea of its own library is wrong at 9.0% ±1.6 of the decisions** (600 stored games): a drawn Room still counts as in the
   library. And the card table has the rules text of only the first half of a two-part card (section 4). I first listed "own face-down
   cards are unknown" here. That was wrong.
8. The bare agent name `phase:hard` drafts like phase but is played by **our** heuristic. Only `phase:hard:play=1:hdraft` plays with phase's own AI. All
   stored baselines used the right name; a new script could easily not.
9. Even a net trained with `--no-ids` can't be loaded for another set.
10. Our own games' card values on DSK agree badly with human win rates (0.10-0.13, against 0.49-0.61 on KTK). Cause unknown.
11. `mtg/SET_COVERAGE.md` is out of date.
12. **The Mac ran out of processes at 21:05.** Line 271 of `~/.bash_profile` (`` eval `ssh-agent -s` ``) starts an ssh-agent in every login shell, none of them
    ever exits, and every Bash call of an agent opens such a shell. At 3,628 of them (limit: 4,000 processes per user) nothing could start for about four
    minutes. I stopped the 376 that my own calls had left. It comes back after about 2,500 more calls, unless that line runs in interactive shells only.
    No queue step failed.

## 9. What was not checked

- Everything in full combat. All nets, decks and bots here played the cut-down game of section 1.
- Whether fine-tuning a carried net on a new set beats training from scratch in the end. Only the head start was measured.
- Whether hiding the heuristic's score costs strength in a PPO run. _(queued)_
- Strength of a net trained on several sets. Only that the training runs, with matching log-probs (2 iterations of 40 games on FDN and DSK).
- A powered cube: there is no list on disk. Only 40 well-known cards were looked up.
- The PC: `multi_set.py` was only run on the Mac.
- A net with random weights as a control. gae08 and the nets without rows, text or both stand in for it.
- Dropped to save queue time: random and nearest-neighbour rows for new cards, and gae08 alone against the heuristic bot.

## What this means for the next run

`play-steps` (stepwise combat on FDN, from c08) started at 20:18, while this was being measured (its record has the state). **Nothing here is a reason
to stop it.** The dead text path and the missing options outside combat cost little on FDN.

**Now, while it is cheap.** Written on the same evening. The Rust rows wait for a compile and their checks:

| Change | Why | State |
|---|---|---|
| Both halves' names in `vocab.rs`, the library deduced by card | 830 cards in 60 sets are unknown in play; on DSK the deduced library is wrong at 9% of the decisions | in the patch |
| The card of face-down, Room, crew and saddle actions | 12 to 16 blind actions per game on DSK and KTK | in the patch |
| All surveil and scry sets up to 4 cards, all orders up to 3 (nets with stepwise combat only) | 19% of FDN games; also cures phase's stuck games on KTK | in the patch |
| `--init` refuses a net of another set | FDN and DSK have the same number of ids: it loaded silently with wrong cards | committed |
| Deck-shape limits from our own decks | the rule on human data, and no other set has the file | committed, its games still to play |
| A `--set` option in the bridge tools | they were written for FDN | committed, its check still to run |

For nets without stepwise combat, FDN games should stay the same to the byte. That is the first check.

**Before the first run on several sets** (each changes the net, so do them together, once):

1. A text encoder that can't die, and rows hidden in part of the games. _(queued)_ In the same step, the rules text of both halves of two-part
   cards (section 4).
2. The heuristic's score hidden in part of the games. A net for every set and cube shouldn't depend on hand-written values. _(queued)_
3. Start from the best FDN net through `distil.py`, not from scratch: it teaches a net of another shape what the old one does.
4. FDN + DSK + KTK, a third of the games each, with M10 held out. DSK alone is a poor test (section 6).

**Not needed now:** a new action space, 32-bit ids, a long card list from the start (`net_to_set.py` can widen a net at any time), a general drafter.

## Appendix: the rules, fixed before measuring

Test A. c08 (trained on FDN only) carried to DSK by card name, arena against the heuristic bot on heuristic-drafted DSK
decks. Best of the carried versions (zero / mean / near rows for unseen cards):
- 0.70 or more: the text path is nearly enough. Go to one net for several sets now; no change of architecture first.
- 0.55 to 0.70: partial transfer. Start a new set from the carried net, and train the text path to stand alone
  (hide the per-card rows part of the time, train on several sets at once) before counting on unseen sets.
- 0.50 or less: nothing transfers beyond copying the heuristic's score (an input of the net). Change the architecture first.
Note: action feature byte 66 is the heuristic's own score, so 0.50 can be had by copying. Only the part above 0.50 is skill.

Test B. The same on FDN with FDN's cards treated as new ("forget"). If FDN-forget is close to c08 as it is (within 0.03),
the per-card rows can go, and the loss on DSK comes from the other set. If FDN-forget is as bad as DSK, the loss comes from
the missing per-card rows: the fix is in training (hide the rows), not in more sets.

Test C. Carried c08 against carried gae08 on DSK decks. On FDN c08 beats gae08 by 0.61 to 0.39. If c08 also wins on DSK
(interval above 0.50), what the bridge run learned is general play; if it is even, the run learned FDN.

Test D. The drafter i03080 carried to DSK, in rooms with heuristic drafters, same player everywhere. Above 0.50 with the
interval: the drafter transfers; at or below: a new set needs its own drafting run from the start.

Test E. 50 heuristic rooms per set. Any stuck, rejected or crashed game blocks a set for training. Refusals per 100 games
more than 5 times FDN's, or time per game more than 2 times FDN's: the set can run but needs engine work first.

Test F (added 18:55, before running). Can the text path stand alone if it is trained to? Three fresh nets of c08's size learn to
imitate c08 from the same FDN self-play games (its full move probabilities):
- "rows + text": as the trainer builds nets today;
- "text only": no per-card rows at all;
- "rows hidden half the time": per-card rows, dropped for half of the training states.
Then FDN and DSK arenas against the heuristic bot.
- If text only is within 0.02 of rows + text on FDN: drop the rows from the next run on.
- If a version beats rows + text on DSK by 0.03 or more (paired interval above 0) and costs less than 0.02 on FDN: train that way
  from the next run on, because it can't be added afterwards.
- If neither helps on DSK: one set isn't enough to learn to read cards, and only training on several sets can fix it.

Test G (added 19:18, before running). The text encoder dies during training: in the bridge run's checkpoints the number of its
256 ReLU units that react to a card falls from 12.2 (start) to 2.2 (iteration 1,960), and 43 of FDN's 281 non-basic cards end
with none, so the text path can't tell those apart. Two more students use an encoder whose units can't die (layer norm, then
GELU): "text only" and "rows hidden half the time".
- If the new encoder beats ReLU in the same student by 0.03 or more on DSK (paired interval above 0), or has a clearly lower
  imitation error on FDN (intervals apart): change the encoder before the next run (a net's weights depend on it, so it can't
  be swapped later).
- Otherwise leave it.

Test H (added 19:25, before running; phase's AI as the baseline). Carried c08 against phase:hard in DSK rooms, heuristic
drafts for both, 100 rooms. On FDN c08 wins 0.566 ±0.020. If it stays above 0.50 with the interval on DSK, a new set never needs
phase's AI as a first opponent or teacher: the carried net is the better start.

Test I (added 19:28, before running). Can the drafter's knowledge of a set be handed to it as numbers instead of being trained
into its weights? Small models learn to copy i03080's picks in FDN drafts from inputs that exist for any set (mana value, colours,
type, the pool's colours, pick number), with and without one more number per card: its weight in the fitted deck scorer. A third
model gets a free vector per card (the ceiling).
- If the scorer weight adds 0.10 or more to the share of equal picks, and ends within 0.05 of the ceiling: give the draft net the
  scorer's weights as inputs from the next run on. Then a new set needs a new scorer (about half an hour of games), not a new drafter.

Test J (added 19:31, before running). Time of one training step (4,096 decisions, Mac GPU) with the cards of 1, 2, 4, 8, 16 and 28
sets in one list, as model.py is now and with logits for the legal actions only. If 8 sets cost more than 1.5 times one set, that
fix goes in before any run on several sets.

Test K (added 20:10, before running). Every option carries the heuristic's own score as an input (action byte 66). How much does c08
lean on it? A copy of c08 that gets the same average score for every option (the input's weights moved into the bias), against the bot
on FDN and DSK, 400 deals each. It matters now: options added for full combat need such a score, or they look odd to a net that leans on it.
- 0.70 or more on FDN: its skill is its own. New options without a score are fine, and c08 is a good start for the next run.
- 0.55 or less: it leans on the score. Every new option needs a heuristic score, or the next run should train without this input.
- Between: in part. Give new options a score, and hide the input in part of the training games.

Test L (added 20:18, after Test K gave 0.480 on FDN and before running). Is the heuristic's score a crutch, or does it hold something the
net can't see otherwise? One more student like "rows + text" that never sees the score, against the student that does, both against
the bot on FDN (same 400 deals), and the imitation error by kind of decision.
- Within 0.03: a crutch. Leave the input out of the next run; then new options need no score.
- More than 0.10 worse: the net's other inputs miss what the heuristic sees. First give the net those inputs (the kinds of decision with
  the largest error show which), and keep the score until then.
- Between: keep the score, and hide it in part of the games.
