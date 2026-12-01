# Wingspan European Expansion — engine specification

This layers on top of `RULES-CORE.md`: every core rule still applies unless a
rule here changes it. It covers the 81 European birds, 5 bonus cards (the two
Automa-only cards are excluded), 5 double-sided goal tiles, and the rules
changes in the European Expansion rulebook.

Markers, as in RULES-CORE.md:
- **[DECISION]**: an ambiguity resolved by the most rule-faithful reading;
  each one is logged in `DECISIONS-PENDING.md` for the user's review.

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **EE**: `rulebooks/WS_EE_Rulebook_r4.pdf` (European Expansion rulebook rev 4, printed page numbers)
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`
- **G<id>**: general ruling in `wingsearch/general.json`
- **N:<bird>**: the bird's appendix note in `wingsearch/master.json` (taken from EE pp.4–10)

Precedence is the core one: printed card > card ruling > rulebook/appendix >
general ruling.

---

## EU-1. Components and setup

EU-1.1 **Game option.** The expansion is a game option: `Config::sets` bit
`Set::European` (`Config::with_sets`). With it, the deck is the 180 core birds
plus the 81 European birds, shuffled together (EE p.2 "Initial Setup").
Without it the game is exactly the core game.

EU-1.2 **Bonus cards.** The 5 European bonus cards (bonus.json `Set ==
european`, excluding the two `[automa]` cards, which are Automa-only, EE p.11)
are shuffled into the bonus deck: 31 cards (EE p.2).

EU-1.3 **Goal tiles.** The 5 European tiles (goals.json, paired by
`Goal`/`Reverse`) join the 8 core tiles; setup draws 4 of the 13 at random,
each with a random side up (EE p.2: "Mix in ... end-of-round goals").

EU-1.4 **Goal board.** EE p.2 recommends the green side with this expansion.
Green is already the engine default; blue stays an option (`GoalSide::Blue`),
scoring 1 per item, max 5, for the new goals too.

EU-1.5 **Bonus keywords.** EE p.2 adds name keywords:
- Cartographer: Eurasian, European, Corsican, Moor;
- Anatomist: back, leg, toe;
- Photographer: coal, grey, honey.

Qualification still comes from master.json's per-bird columns (RULES-CORE
§8.2); `tests/data.rs` checks that every European bird with one of these
keywords has the flag. **[DECISION]** "honey" (European Honey Buzzard) does
not count for Photographer: B:European Honey Buzzard 20201009 / G20201009 say
it stopped being a keyword with the Oceania rulebook, and wingsearch agrees.
Black Redstart is not an Anatomist bird (B:Black Redstart 20191207).

EU-1.6 **Power colours.** European birds add teal ROUND END powers. The 81
birds: 38 brown, 18 white, 5 pink, 20 teal (wingsearch `Color`).

## EU-2. Round structure

EU-2.1 **End of round** (EE p.1 reference tile; EE p.2 "Round end (teal)"):
1. Round-end (teal) powers.
   - Resolved in player order, starting with the player who went first this round.
   - Each player resolves their own teal birds in any order they choose
     (EE p.2; G20191004). The engine asks "which next, or stop" (`TealPick`).
   - Every teal power is optional (G20220326), so `Stop` declines the rest.
   - They trigger every round after the bird is played (G20210920).
   - They do NOT trigger pink powers (EE p.2; B:European Goldfinch 20200531):
     no turn is in progress. The engine sets `GameState::round_end`.
   - A bird played during this step (Yellowhammer family) whose power is teal
     may be resolved in the same step, among the player's remaining teal powers
     (B:Yellowhammer 20230910, B:White Wagtail 20191204).
2. Score the round's goal.
3. Remove all action cubes.
4. Discard the tray and refill it.
5. Pass the first-player token clockwise.

In a core-only game, steps 1–3 reduce to the core order (no teal birds; cube
positions matter to nothing).

EU-2.2 **Action cubes stay where they were used** until step 3 (EE p.2). The
engine tracks each player's cubes per row: play a bird, forest (gain food),
grassland (lay eggs), wetland (draw cards) (`Player::cubes_on`). They are read by:
- "for each action cube on [another player's] [habitat]" (Dunnock, Eurasian
  Magpie, Hooded Crow: grassland; Greater Flamingo: wetland);
- "if you used all 4 types of actions this round" (Yellowhammer family): every
  row has at least one of your cubes.

**[DECISION]** "Choose 1 other player. For each cube ..." gives a benefit that
only grows with the count and may always be taken in part (N:Hooded Crow: "You
may tuck cards up to the number of action cubes"; RULES-CORE §5.3). The engine
picks the other player with the most cubes in that row; a smaller count is
never better.

## EU-3. New mechanics

EU-3.1 **Stealing** (Black-Headed Gull, Common Kingfisher, Eurasian Jay,
Red-Backed Shrike, Little Owl; EE p.4):
- Take 1 of the named food from another player's personal supply (never their
  cached food); the stealer chooses the player and, for "[wild]", the type.
- Having food stolen is not a benefit: the victim has no say (G20221121b).
- The victim then gains 1 die of their choice from the birdfeeder, which need
  not match the stolen type (N:Black-Headed Gull). Normal feeder rules apply
  (reset when uniform, refill when empty). The victim may decline the die
  (RULES-CORE Q11: it affects the other players).
- Usable only if some other player has that food.
- **[DECISION]** Stolen food is not "gained" for European Robin (§EU-3.3): the
  cards say "steal", not "gain".

EU-3.2 **Spendable caches** (Coal Tit, Eurasian Nuthatch; EE p.5):
- [seed] cached on these birds may be spent at any time, i.e. wherever a
  [seed] from the supply may be spent (B:Coal Tit 20200116): paying for a bird
  (with 2-for-1), and costs inside powers (discards, trades; B:Eurasian
  Nuthatch 20201010b). This includes seed another power cached there
  (B:Eurasian Nuthatch 20200812).
- It is not in the supply: it does not count for "food in supply" goals or for
  powers that check the supply (B:Coal Tit 20250524), nor for the final
  tie-break (B:Coal Tit 20200203), and it cannot be stolen.
- Caching from "your supply" (Eurasian Nutcracker) is not spending, so it uses
  the supply only.
- **[DECISION] E4** When a [seed] is spent and both the supply and a
  spendable cache hold one, the cache costs 1 point and keeps 1 supply token.
  Points outrank the tie-break, and a smaller supply is otherwise never worse
  (steals take from the supply; Eurasian Nutcracker only moves supply seed
  into caches), so the supply is used, except when the source can matter:
  then the player chooses (`PFrame::SeedSource`, asked right after the
  payment's power step). It can matter (revised): while a "food in supply"
  goal is still to be scored (this round or later); with Asia in the game
  (Winter Feeder scores the supply, B:Winter Feeder 20250524); and while a
  bird that could later discard the cache is not known to be out of reach
  (a Common Buzzard family bird played on top of the caching bird, §EU-7.1,
  or a Southern Cassowary replacing it, RULES-OCEANIA §OC-7.9; "out of reach"
  = on a mat or publicly tucked). Cached seed is spent when the supply has
  none.

EU-3.3 **"A type you already gained this turn"** (European Robin; N:European
Robin; B:European Robin 20200422): the active player's food types gained so
far this turn, from any source (the gain-food action, feeder or supply
powers), are tracked in `GameState::turn_gained`.
- **[DECISION]** Effects worded "gain" count, including "gain ... and cache it"
  (Coal Tit, Northern Gannet). Effects worded "cache ... from the supply",
  "steal" or "trade ... for" a received token count only where the card says
  gain (Green Heron's received food is treated as gained).

EU-3.4 **New pink triggers** (EE p.4, p.6, p.8):
- "When another player takes the gain-food action" (Eurasian Tree Sparrow,
  Eurasian Golden Oriole): the action only, not food from powers (B:Eurasian
  Tree Sparrow 20200411), whatever food it yields. The pink is offered at the
  trigger; if used, it is spent then (B:Eurasian Tree Sparrow 20200725), and
  the die is taken **at the end of that player's turn**. If no die shows the
  food then (after an optional reset when uniform), nothing is gained.
- "When another player takes the lay-eggs action" (Common Cuckoo): lay 1 egg on
  another of your birds with a bowl or ground nest (star nests count, N:Common
  Cuckoo).
- "When another player tucks a card for any reason" (European Goldfinch, Snow
  Bunting). Tucking includes every tuck from hand or deck, a predator's tucked
  card, paying a bird's cost with cards (§EU-7.2), and a bird covered by a bird
  played on top of it (§EU-7.1).
  - It never triggers on its owner's turn, including when another player's
    pink power makes them tuck during it (B:Snow Bunting 20220211).
  - It triggers once however many cards the event tucked (B:European Goldfinch
    20200531), and like every pink it resolves when the power that tucked has
    finished (RULES-CORE §5.6; G20200330). The engine records who tucked
    (`GameState::pending_tuck`) and opens the windows at the next boundary
    between powers.
  - A pink power's own tuck (Horned Lark, Snow Bunting, European Goldfinch) can
    trigger a third player's tuck pink; each pink still fires at most once
    between its owner's turns, so chains end.
  - **[DECISION] E7 addendum**: the tuck windows open at the first boundary
    after the tucking power, which can be a pink window already queued for
    the same event (the "plays a bird" pinks of a bird played on top or paid
    with cards, §EU-7.1–7.2, or a predator's success). The tuck windows then
    resolve **before** those already-queued play/predator pinks. No source
    orders pinks of different triggers of one event.
  - European Goldfinch is offered (yes/no), not automatic: its deck tuck opens
    other players' tuck windows and shrinks the deck, so declining can affect
    others (RULES-CORE Q11, [DECISION] E18).
- **End-of-turn pink effects** (Tree Sparrow family's die, Snow Bunting's draw)
  resolve after the active player's own end-of-turn obligations (§EU-3.5,
  RULES-CORE §4.7) and before the tray is refilled (B:Snow Bunting 20191229),
  in turn order from the active player's left. **[DECISION]** The relative
  order of the active player's obligations and other players' effects is not
  given by any source; obligations first.

EU-3.5 **Cards held aside** (Great Crested Grebe, Wilson's Storm-Petrel; EE p.7;
B:Great Crested Grebe 20231204):
- "Draw 1 card for each empty card slot in this row": the uncovered spaces of
  the bird's row (5 minus the spaces covered, §EU-4.1). Each card comes from
  the tray or the deck.
- The cards are kept apart from the hand (`GameState::aside`) and cannot be
  played, tucked or discarded this turn.
- At the end of the turn, keep 1 and discard the rest. This comes before the
  other end-of-turn obligations (**[DECISION]**: the player may order them,
  G20191010, and keeping first is never worse because it can only add a card
  to the hand).
- **[DECISION]** Two activations in one turn (a repeat power) keep 2 cards in
  total from the combined pile.

EU-3.6 **Reset the birdfeeder, then gain** (Bullfinch, Hawfinch, European
Bee-Eater, Great Tit; European Honey Buzzard at round end; EE p.4–5):
- The reset rerolls all 5 dice, including dice outside the feeder
  (B:European Honey Buzzard 20240225).
- The power then gains from the new dice; if the food is not there, nothing is
  gained (N:Bullfinch). The dual face gives [invertebrate] or [seed]
  (B:Hawfinch 20250410).
- The general per-take reset of RULES-CORE §6.3 still applies to the single-die
  gains. Honey Buzzard's "gain all" follows RULES-CORE §5.18 (no second reset).

EU-3.7 **Eggs that can hurt** ([DECISION] E17; RULES-CORE §5.3, G20200404:
a player may take part of a benefit). An egg on your own bird is never worse
for you (RULES-CORE Q11 lays it without asking) except:
- while a "birds with no eggs" goal (§EU-5.1) is still to be scored, in this
  round (its round end included) or a later one;
- while you have a Lesser Whitethroat / Black Redstart ("a habitat with no
  eggs", §EU-7.4) on your mat or in your hand, before the last round end.

When either holds (`power::egg_can_hurt`), every power-driven egg may be
declined, egg by egg: "all players lay" and every other `LayNest` egg of a
power that was not itself just offered (Stop), the eggs on several birds
(Bobolink family, Red-Legged Partridge, White-Breasted Woodswallow's row,
`PFrame::LayPick`, birds in slot order), several eggs on one bird (Thekla's
Lark, Dunnock, Common Goldeneye, Noisy Miner, Black-Shouldered Kite, Red-Winged
Parrot, Southern Cassowary, `PFrame::LaySome`), Eleonora's Falcon's egg after
the roll, the egg after a tuck (TuckThen), and Pheasant Coucal (then offered,
not automatic). Laying none is not offered where the power's own yes/no or
pick just asked (it would repeat that "no"). Otherwise eggs are laid as
before, so core-only games are unchanged. Short-Toed Treecreeper may then
also discard an egg with no bird to play (§EU-7.7).

## EU-4. The mat: sideways birds and columns

EU-4.1 **Sideways birds** (Long-Tailed Tit, Common Blackbird: forest; European
Roller: grassland; Grey Heron: wetland; EE p.10):
- When placed, the bird goes sideways and covers 2 spaces of its row. The egg
  cost paid is the lower one (the cost of the first of the 2 spaces).
- In the 5th column it is played upright like any other bird, forgoing the
  power (N:Long-Tailed Tit).
- It counts as 1 bird whenever birds are counted, for goals and bonus cards
  (B:Common Blackbird 20201104b; B:Grey Heron 20220830).
- Both spaces are filled: the row's leftmost exposed space, the column of the
  action, the egg cost of the next bird and "empty card slots in this row" all
  count spaces, and it can complete two columns for the filled-columns goal.
- A bird played on top of it (§EU-7.1) is also sideways and covers both spaces
  (B:Grey Heron 03b, 20200218).
- **[DECISION]** Placing it sideways is optional (every power is optional,
  RULES-CORE §5.2), and unlike the self-only benefits of Q11 declining can be
  better (it keeps room for more birds), so the engine asks Yes/No.
- The engine keeps birds indexed by position in the row (`Step::Slot(h, i)`);
  `Player::spaces_in`, `space_of` and `bird_at_space` translate to spaces.

EU-4.2 **Columns.** "This column" (Red-Legged Partridge) and "column" for the
filled-columns goal and Behaviorist are mat columns (spaces). A sideways bird
belongs to both columns it covers. "This bird counts double" never adds a
filled column (B:Cetti's Warbler 20220914). A mover enters the leftmost
exposed space of the other row (RULES-CORE §5.10) and needs one free space.

## EU-5. End-of-round goals (EE p.3)

EU-5.1 The 10 new goal sides, tiles paired as in goals.json:

| tile | side A | side B |
|---|---|---|
| 1 | birds in one row: your birds in the habitat with the most birds | filled columns: columns whose 3 spaces are all filled |
| 2 | birds with no eggs | birds worth more than 4 points (printed) |
| 3 | birds with at least 1 tucked card | food cost of played birds: the printed cost, counting 1 for a "/" cost |
| 4 | bird cards in hand | food tokens in your personal supply (not cached food) |
| 5 | birds with a brown power | birds with a white power or no power |

All count played birds only (G20230827), at the moment the goal is scored,
i.e. after the round-end powers (§EU-2.1). Scoring is the core green or blue
scoring (RULES-CORE §9.2–9.3). "Birds with tucked cards" ignores the birds'
powers (B:Mute Swan 20220322).

EU-5.2 **Counts double** (Eurasian Green Woodpecker, Greylag Goose, Cetti's
Warbler; EE p.10): the bird counts as 2 birds for an end-of-round goal that
counts birds and that it qualifies for. It is never doubled for goals that
count something else (eggs, sets of eggs, food cost, filled columns, cards in
hand), for bonus cards, or for points (N:Cetti's Warbler; B:Cetti's Warbler
20200405b, 20220914; B:Greylag Goose 20210123). In hand it counts for nothing
(G20191202). Doubling applies to the core goals too (birds in a habitat, total
birds, nest birds with an egg). It may push a habitat above 5 (B:Greylag Goose
20231122). It has no decision: never worse, applied automatically.

## EU-6. Bonus cards (bonus.json; EE p.2 card images)

EU-6.1 **Behaviorist**: 3 points per column whose 3 birds show 3 different
power colours; no power counts as white (B:Behaviorist 20220814: a column is
one mat column across the three habitats). **[DECISION]** A sideways bird is
in both columns it covers (§EU-4.2).

EU-6.2 **Bird Bander**: birds that can live in more than one habitat; 4–5
birds: 4 points; 6+: 7. (master.json column; `tests/data.rs` checks it equals
"more than one habitat icon" for every bird.)

EU-6.3 **Citizen Scientist**: birds with at least 1 tucked card; 4–6 birds: 3
points; 7+: 6.

EU-6.4 **Diet Specialist**: birds whose food cost is exactly 3 food (a "/" cost
is 1 food); 2–3 birds: 3 points; 4+: 6. (master.json column, checked against
`Total food cost == 3`.)

EU-6.5 **Ethologist**: in any one habitat, 2 points per different power colour;
no power counts as white. The best habitat scores (B:Ethologist 20230309).

## EU-7. Power families

Each family lists its birds; encodings are in `src/data/powers.rs`
(`european_power`). All RULES-CORE §5 rules apply.

EU-7.1 **Play on top** (Common Buzzard, Red Kite, Eurasian Hobby, Montagu's
Harrier; WHEN PLAYED, alternative cost "*"; EE p.9):
- Instead of paying any cost (food and eggs), the bird may be played on top of
  one of your birds in a habitat it can live in (B:Montagu's Harrier 03c), in
  any column, even in a full row.
- The covered bird becomes a tucked card (public: it was face up); cards tucked
  behind it stay; its eggs and cached food are discarded (N:Common Buzzard).
- This counts as playing a bird in that habitat (B:Red Kite 20240714a), as
  tucking a card and as a predator succeeding (N:Common Buzzard), for pinks.
- It may also be paid normally. "Play another bird ... paying its normal cost"
  allows the alternative (G20200511).

EU-7.2 **Pay [rodent] with cards** (Bonelli's Eagle, Eastern Imperial Eagle,
Eurasian Sparrowhawk, Northern Goshawk; EE p.9):
- For each [rodent] in the cost, a card from hand may be paid instead; the paid
  cards are tucked behind the bird once it is placed.
- This is a cost choice made while paying (egg cost, then cards, then food),
  so a bird with no rodents to spare is playable with cards alone. 2-for-1 still
  applies to the food that remains.
- Paying with at least 1 card counts as tucking and as a predator success
  (N:Bonelli's Eagle). Played for free, nothing is tucked (B:Bonelli's Eagle 20260124).
- Cards are chosen in ascending id (they commute).

EU-7.3 **Food powers** (EE pp.4–5):
- Coal Tit, Eurasian Nuthatch: gain 1 [seed] from the supply and cache it (§EU-3.2).
- Black Woodpecker: gain all [invertebrate] in the feeder (RULES-CORE §5.18, N:Black Woodpecker).
- Bullfinch ([seed] or [fruit]), Hawfinch ([seed]), European Bee-Eater
  ([invertebrate]), Great Tit (any die): §EU-3.6.
- Parrot Crossbill: remove any 1 die from the feeder (it goes outside; an
  emptied feeder refills), then gain 1 [seed] from the supply, whatever the die
  (N:Parrot Crossbill). The feeder may be reset first when uniform
  (B:Parrot Crossbill 20220528).
- Steal: §EU-3.1.
- European Robin: §EU-3.3.
- Bluethroat, Common Nightingale: choose a food type; every player gains 1 from
  the supply.
- White-Backed Woodpecker: gain 1 die (B:White-Backed Woodpecker 20191126b).
- Eurasian Nutcracker: choose 1–5 birds in your forest; cache 1 [seed] from
  your supply on each (B:Eurasian Nutcracker 20200110). Birds in column order.
- European Honey Buzzard (teal): §EU-3.6.
- Carrion Crow, Griffon Vulture (teal): any 1 player including yourself; cache
  1 [rodent] here per predator that player has on their mat. **[DECISION]** The
  player with the most predators (a smaller count is never better).
- Eurasian Magpie (teal): per cube on another player's grassland (§EU-2.2),
  cache 1 food from the supply on any of your birds (N:Eurasian Magpie).
  **[DECISION]** Cached food is worth 1 point wherever it is, except [seed] on a
  spendable-cache bird, which can also be spent; so it is all cached as [seed]
  on your first Coal Tit/Eurasian Nuthatch if you have one, else on the Magpie.
- Eurasian Tree Sparrow ([seed]), Eurasian Golden Oriole ([invertebrate] or
  [fruit]) (pink): §EU-3.4.

EU-7.4 **Egg powers** (EE p.6):
- Dunnock (teal): an egg on this bird per cube on another player's grassland.
- Thekla's Lark: discard 1 [seed] (from the supply or a spendable cache, §EU-3.2)
  to lay 2 eggs on this bird. Usable only with room on it (otherwise the
  payment is wasted).
- Common Goldeneye (teal): an egg on this bird per other cavity bird you have,
  star nests included (B:Common Goldeneye 20250312).
- Common Cuckoo (pink): §EU-3.4.
- Lesser Whitethroat, Black Redstart (teal): choose a habitat with at least 1
  bird and no eggs; lay 1 egg on each bird there, or only some
  (B:Black Redstart 20201203). Birds in column order; at least one.
- Red-Legged Partridge: 1 egg on each bird in this column, itself included,
  where there is room (B:Red-Legged Partridge 20200430; §EU-4.2).
- Eleonora's Falcon: roll the dice outside the feeder; if any shows a
  [rodent], lay 1 egg on this bird. It is a predator power (B:Eleonora's Falcon
  20200127); a hit is a success (RULES-CORE §5.13, Q5).

EU-7.5 **Card-drawing powers** (EE p.7):
- Black-Throated Diver, White-Throated Dipper, White Stork: discard the face-up
  cards, refill the tray, then take 1 of the new face-up cards. Usable when the
  tray can be refilled.
- Common Little Bittern ([grassland]), Squacco Heron ([wetland]): take 1 face-up
  card that can live in that habitat; usable only if there is one (N:Squacco Heron).
- Savi's Warbler: draw 2 (tray or deck); every other player draws 1 from the
  deck, in turn order (N:Savi's Warbler).
- Great Crested Grebe, Wilson's Storm-Petrel: §EU-3.5.

EU-7.6 **Flocking powers** (EE p.8):
- Common Chaffinch, Common Chiffchaff: choose 1–5 birds in this habitat; tuck
  1 card from hand behind each (birds need no tucking power, N:Common Chaffinch).
- Mute Swan: 1–3 birds in your wetland; if at least 1 card was tucked, draw 1
  card (only 1, N:Mute Swan). A flocking power (B:Mute Swan 20200127).
- Ruff (teal): tuck up to 3 cards from hand behind this bird, then draw 1 card
  per card tucked; drawn cards cannot be tucked (B:Ruff 20201119).
- Hooded Crow (teal, grassland), Greater Flamingo (brown, wetland; B:Greater
  Flamingo 20191127): choose 1 other player; per cube on their row, tuck 1 card
  from hand behind this bird, then draw as many as you tucked (B:Hooded Crow
  20220926). Up to the cube count (N:Hooded Crow), §EU-2.2.
- Audouin's Gull: draw 2 from the deck; tuck 1 behind this bird, keep the other.
- Common Swift ([invertebrate]), House Sparrow ([seed]), Common Starling and
  Eurasian Collared-Dove (any food, mixed allowed, B:Common Starling 20210301)
  (teal): discard up to 5 of that food; tuck 1 card from the deck behind this
  bird for each. No 2-for-1 (B:Common Swift 20220523); a spendable cache counts
  (§EU-3.2). A discard is only offered while a card remains to tuck for it.
- European Goldfinch, Snow Bunting (pink): §EU-3.4. Snow Bunting must tuck to
  draw (B:Snow Bunting 20220916).
- In multi-card tucks, cards go in ascending id and birds in column order
  (canonical orders: they commute).

EU-7.7 **Other powers** (EE p.10):
- Long-Tailed Tit, Common Blackbird, European Roller, Grey Heron: §EU-4.1.
- Eurasian Green Woodpecker, Greylag Goose, Cetti's Warbler: §EU-5.2.
- Common Moorhen (discard 1 food, then play a bird in wetland), Goldcrest
  (discard 1 card, forest), Short-Toed Treecreeper (discard 1 egg from any bird,
  forest): "If you do, play another bird in your [habitat], paying its normal
  food and egg cost." The bird's WHEN PLAYED power resolves and "plays a bird"
  pinks trigger (B:Goldcrest 20200716a). Costs that leave no bird playable
  there are pruned (paying for a play that cannot happen is strictly
  dominated), except payments with value of their own: an egg while an egg
  can hurt (§EU-3.7), and [nectar] with Oceania (it goes to the spent-nectar
  space and counts for the majority, RULES-OCEANIA §OC-2.3) ([DECISION] E15).
  After paying, Stop is offered only if no bird can be played (stopping after
  paying is dominated by not paying; `PlaySrc::Paid`), except after such a
  payment, when the play is an ordinary optional one (`PlaySrc::Extra`).
- Yellowhammer, Moltoni's Warbler, White Wagtail (teal): if you used all 4
  types of actions this round (§EU-2.2), play another bird in any habitat,
  paying its normal cost. Its WHEN PLAYED power resolves; a teal power on it
  may resolve in the same round-end step (§EU-2.1). No pinks trigger.

EU-7.8 **Draw 1 new bonus card, then ...** (EE p.10): the bonus card goes to
hand first and may be looked at before the rest (N:Red Knot). Using the power
commits to all of it (B:Red Knot 20250928).
- Red Knot, Black-Tailed Godwit: then draw 3 cards (tray or deck) and keep 1;
  the other 2 are discarded.
- Corsican Nuthatch: then gain 1 die from the feeder.
- Snowy Owl, Little Bustard: then draw 1 card, or lay 1 egg on any bird.
- European Turtle Dove: then exactly one of: gain 1 die, lay 1 egg on any bird,
  or draw 1 card (B:European Turtle Dove 20241206).
- Options that can do nothing (no room for an egg, no card anywhere) are not
  offered.

## EU-8. Engine notes

EU-8.1 **Hidden information.** New hidden zones: the active player's held-aside
cards (§EU-3.5) and cards drawn for a keep/tuck choice (`GameState::drawn`,
§EU-7.8), private to their holder except cards taken from the tray
(`GameState::held_public`). `determinize` resamples them with the other hidden
cards. Cards paid for [rodent] (§EU-7.2) are tucked: hidden from others unless
they were publicly known in hand.

EU-8.2 **Unchanged core.** A core-only game takes exactly the same decisions,
chance events and results as before (checked by the fuzz totals).
