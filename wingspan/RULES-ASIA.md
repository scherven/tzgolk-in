# Wingspan Asia — engine specification (birds and rules only)

This layers on top of `RULES-CORE.md` and composes with `RULES-EUROPEAN.md`
and `RULES-OCEANIA.md`: every rule there still applies unless a rule here
changes it. It covers the 90 Asia birds, the 11 new Asia bonus cards, and the
rules a standard (competitive, 2–5 player) game needs when the Asia cards are
shuffled into it. **Duet mode and Flock mode are not implemented** (user
decision): see AS-1.2 for everything left out and why.

Markers, as in RULES-CORE.md:
- **[DECISION]**: an ambiguity resolved by the most rule-faithful reading;
  each one is logged in `DECISIONS-PENDING.md` (A1, A2, …) for the user's review.

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **AR**: `rulebooks/WS_Asia_Rulebook_r9.pdf` (printed page numbers)
- **AA**: `rulebooks/WS_Asia_Appendix_r7.pdf` (printed page numbers)
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`
- **N:<bird>**: the bird's appendix note in `wingsearch/master.json` (from AA pp.4–12)
- **G<id>**: general ruling in `wingsearch/general.json`

Precedence is the core one: printed card > card ruling > rulebook/appendix >
general ruling.

---

## AS-1. Components and setup

AS-1.1 **Game option.** `Config::sets` bit `Set::Asia` (`Config::asia`). The
90 Asia birds (master.json `Set == asia`) are shuffled into the deck with the
others (AR p.2: "You may combine these bird cards and bonus cards with the
Wingspan core game and other expansions"). Without the bit the game is
exactly the core (or core + European / Oceania) game.

AS-1.2 **What applies to a standard game.** AR p.2: "there are no new rules
to learn in this expansion unless you're playing in Duet or Flock mode ...
there are some new bird powers described in the Appendix." So a standard game
with Asia adds the birds, their powers (§AS-3, §AS-5) and the bonus cards
(§AS-1.3). **[DECISION] A1** — left out, because they exist only for a mode
the user excluded or for solo play:
- Duet mode (AR pp.2, 4, 10, 14): the Duet map, the 30 Duet tokens, the 12
  red-cornered Duet end-of-round goal tiles (goals.json `Set == asia`, all of
  them Duet tiles), Duet round-end scoring and first-player rule;
- Flock mode (AR pp.3, 11, 13, 14): 6–7 players, two groups, the turn-order
  dial, the Flock goal board, friendly ties;
- the two Automa bonus cards (bonus.json `[automa]`), as for the other sets;
- the Asia box's own goal mat, dice, tray and player mats are copies of the
  core ones (AR p.2: "use the inside section of the mat"), so nothing changes.

AS-1.3 **Bonus cards.** The 11 new Asia bonus cards (bonus.json `Set == asia`
minus the two Automa cards; AR p.1 lists "14 bonus cards (3 repeated from base
game with updated lists)") join the bonus deck. **[DECISION] A1**: the
reprinted Photographer, Cartographer and Anatomist are not added (AR p.15:
"you can discard the originals, as the new versions have more detailed
descriptions"; one copy of each stays, with the core VP, RULES-CORE Q2). The
core Historian stays in the deck: AR p.16 only suggests leaving it out ("you'll
probably want to"), it is not a rule.

AS-1.4 **Goals.** Asia adds no goal tile to a standard game (AS-1.2); goals
are drawn from the tiles of the other sets in play.

AS-1.5 **Mats and dice.** Unchanged: core mats and dice, or the Oceania ones
when Oceania is in play (RULES-OCEANIA §OC-1.4–1.5).

AS-1.6 **Power colours.** The 90 birds: 54 brown, 15 white, 2 pink, 16 teal,
3 yellow (wingsearch `Color`); 13 predators, 16 flocking birds. Teal round-end
powers work as in RULES-EUROPEAN §EU-2.1 (AR p.13) and yellow game-end powers
as in RULES-OCEANIA §OC-4.2 (AR p.13), whatever other sets are in play.

AS-1.7 **Bonus keywords.** AA p.2 gives the full keyword lists of
Photographer, Cartographer and Anatomist. Qualification comes from the
master.json columns (RULES-CORE §8.2), corrected where a higher source says
otherwise (`tools/gen_cards.py` `FLAG_OVERRIDES`):
- Coppersmith Barbet is **not** a Photographer bird (AA p.2; wingsearch marks it);
- Desert Wheatear **is** an Anatomist bird ("ear", B:Desert Wheatear 20240909);
- Azure Tit and Willow Tit are not Anatomist birds (AA p.2: "tit" is not a
  body part); **[DECISION] A2**: White-Browed Tit-Warbler, named in the same
  AA p.2 sentence, is not one either, although "brow" is on the list;
- Baya Weaver is not Photographer (B:Baya Weaver 20230529), Red Junglefowl
  is Cartographer ("jungle", B:Red Junglefowl 20241104), Violet Cuckoo is
  Photographer (B:Violet Cuckoo 20191203c).
The flags do not depend on the sets in play: wingsearch's columns already
apply the full keyword lists to every bird, and the three corrections above
are Asia birds.

## AS-2. Round and game end

AS-2.1 **Round end** (AR p.4, p.14): unchanged (RULES-EUROPEAN §EU-2.1;
RULES-OCEANIA §OC-4.1 with Oceania). Round-end powers do not trigger pink
powers (AR p.13).

AS-2.2 **Game end** (AR p.13): with Asia in play the game-end (yellow) powers
step of RULES-OCEANIA §OC-4.2 runs after the round-4 goal (`Config::
game_end_powers`), clockwise from round 4's first player (B:Greater Adjutant
20250912); each player picks the order of their own.

AS-2.3 **"If you used all 4 types of action this round"** (Gray Wagtail,
Black-Naped Oriole): at least one of your cubes on each of the four rows
(RULES-EUROPEAN §EU-2.2; N:Gray Wagtail, N:Black-Naped Oriole).

## AS-3. New mechanics

AS-3.1 **Roll any die** (AA p.4: "you can take a die from inside or outside
the birdfeeder. Roll it outside the birdfeeder, and leave it outside";
B:Eurasian Kestrel 20221111, B:Great Cormorant 20230107).
- The player chooses which dice: any mix of dice in the feeder and dice
  outside it. Dice taken from the feeder stay outside afterwards.
- **[DECISION] A22**: the choice is `PFrame::DicePick`: feeder dice one at a
  time, faces in non-decreasing order (they commute), then Stop = "the rest
  come from outside", legal only when enough dice are outside. Dice outside
  the feeder have no tracked face (they are rolled anyway).
- A feeder emptied by the choice is refilled once the rolling is done
  (B:Forest Owlet 20221216). The engine refills at once, before the roll: the
  power's dice are independent of the feeder's, so nothing observable differs.
- The roll is `Frame::RollDice`; its outcome is the set of the power's foods
  shown (a dual face shows both of its foods: N:Sri Lanka Frogmouth counts
  [invertebrate]/[seed] as [invertebrate]).

AS-3.2 **Push your luck with dice** (Brahminy Kite, Forest Owlet, Purple
Heron, White-Throated Kingfisher; N:Brahminy Kite): choose the dice once, then
roll them up to 3 times. Each roll showing one of the foods caches 1 food on
the bird; a roll showing none ends the power and the food it cached goes back.
After a success the player may stop (`PFrame::LuckMore`).
- **[DECISION] A3**: the food returned is the food cached by *this
  activation* (the appendix wording) rather than "this turn" (the card);
  they differ only when the power runs twice in one turn (a repeat).
- **[DECISION] A3**: when several of the foods show, [rodent] and then [fish]
  are cached first: nothing reads the type of food cached on these birds
  except Pellet Dissector, which counts [fish] and [rodent].
- It is a predator success when the activation ends with food kept (a stop,
  or the third success); a miss is not.

AS-3.3 **Push your luck with cards** (Eurasian Eagle-Owl, Eurasian
Marsh-Harrier; N:Eurasian Eagle-Owl): up to 3 times, draw the top card of the
deck; once the drawn cards' wingspans total 110 cm or more, the power fails and
they are discarded; otherwise the player may draw again or stop, and on a stop
(or after the third card) they are tucked behind the bird (a predator success).
- **[DECISION] A4**: the drawn cards are revealed to everyone, as hunted cards
  are (RULES-CORE Q8); they wait in `GameState::drawn`.
- A star (wild) wingspan may be any positive length (N:Eurasian Eagle-Owl):
  the smallest, which counts as 0 (the sums are whole centimetres).

AS-3.4 **Neighbours** (B:Eurasian Hoopoe 20240714, B:Rose-Ringed Parakeet
20221005): the players directly to your left and right; left is the next seat
clockwise (RULES-OCEANIA §OC-1.7). With 2 players the opponent is your only
neighbour, counted once (N:Eurasian Hoopoe).

AS-3.5 **Going over the egg limit** (Asian Koel: 3 over; Violet Cuckoo: 2
over; N:Asian Koel): only these pink powers may lay on a bird at or over its
limit; every other effect still sees the limit (the engine's room is 0 for
such a bird). A bird with no nest never receives one; a bird with a nest and
an egg limit of 0 may (B:Violet Cuckoo 20221230). An over-full bird still has a
"completely full nest" (§AS-4.1). **[DECISION] A15**.

AS-3.6 **Moving a bird to a neighbour's mat** (Blue Rock-Thrush: left;
Spotted Dove: right; N:Spotted Dove): only if no bird is to its right. Only the
card moves, into the leftmost open space of the habitat the owner chooses (a
row with room); its eggs and cached food are discarded and its tucked cards
too (B:Spotted Dove 20240111). The receiving player cannot decline. Then the
owner draws 3 cards (tray or deck). **[DECISION] A5**: the tucked cards leave
play (`GameState::tucked_lost`), as for Southern Cassowary ([DECISION] O21).

AS-3.7 **Scoring a bonus card now** (Great Indian Bustard, Red-Crowned Crane;
N:Great Indian Bustard): choose one of your bonus cards and score it against
the game as it stands, ignoring "at game end" (B:Red-Crowned Crane 20221226,
B:Great Indian Bustard 20250201); cache that many food on the bird. Bustard
caches [seed] and the card is also scored normally at game end if still held
(B:Great Indian Bustard 20240120); Crane caches [wild], then the card is
discarded (to the public bonus discard pile, B:Red-Crowned Crane 20220804) and
a new one drawn. **[DECISION] A9**: the scored card is shown (made public);
Crane's [wild] is cached as [rodent] (only Pellet Dissector reads the type of
cached food, and it counts [rodent]). The Crane may be declined at the card
choice (it discards the card, so declining can be better); the Bustard,
which keeps the card and only caches, is applied.

AS-3.8 **Copying a neighbour's bonus card** (Greater Adjutant: left; Indian
Vulture: right; game end): score one of the neighbour's bonus cards as if it
were yours, against your own birds (`Player::copied`, scored in
`score::breakdown`). The neighbour still scores it (B:Indian Vulture 20250113).
In a 2-player game both birds may copy the same card (N:Greater Adjutant).
**[DECISION] A8**: the neighbour shows their bonus cards "to you" (N:Indian
Vulture); the engine reveals them to everyone (`bonus_public`): it is the
game end, so the only later decisions are other game-end powers.

AS-3.9 **Copying a WHEN PLAYED power** (Rose-Ringed Parakeet; N:Rose-Ringed
Parakeet; B:Rose-Ringed Parakeet 20251108, 20250514): choose a white power on a
bird of either neighbour and resolve it as if printed on the Parakeet (your
board, your Parakeet's habitat for "this habitat", its slot for eggs, tucks and
caches). A copied "play another bird in [habitat]" plays into that habitat.
**[DECISION] A6**:
- the neighbour and the bird are chosen (`CopyWhiteSeat`, `CopyWhitePick`),
  with a Stop that declines the whole power; a copied power that is otherwise
  offered (Oystercatcher, Masked Lapwing, Eurasian Hoopoe, …) then runs at
  once (the pick was its offer, RULES-CORE Q11);
- alternative-cost powers (Common Buzzard family, Bonelli's Eagle family,
  Southern Cassowary) do nothing for a bird already placed (B:Bonelli's Eagle
  20250514) and are not offered. **Not modelled**: AA p.12 lets the Parakeet
  pay a copied alternative food cost, which would need the copy chosen before
  the Parakeet is paid for;
- a sideways power (§EU-4.1) is offered only if the copied bird could be
  placed in the Parakeet's habitat (AA p.12: not Grey Heron); the Parakeet is
  then placed sideways (yes/no) where 2 spaces are free;
- loop guard: the Parakeet's own power is never copied (as [DECISION] O17).
The copied power does not make the Parakeet count for Endangered Species
Protector (B:Rose-Ringed Parakeet 20260206): bonus flags are printed data.

AS-3.10 **"This turn"** (`GameState::laid_turn`, `fed_turn`, `verditer`,
cleared at every turn start and at round end):
- Grandala: "if you laid an egg on this bird this turn" — any egg the active
  player laid on that bird earlier this turn, by any means; a copy tests the
  copying bird (N:Grandala). **[DECISION] A11**.
- Verditer Flycatcher: "if you have gained a [invertebrate] from the
  birdfeeder on this turn" — from the gain-food action or any power taking a
  die (not food cached straight from the feeder, nor from the supply). N:
  the [invertebrate] may be gained before **or after** the activation; once
  per turn, 1 [fruit] in all. **[DECISION] A12**: activated with no such
  [invertebrate] yet, the power waits; the first later [invertebrate] from
  the feeder this turn gives the [fruit]. A second activation (repeat, copy)
  in the same turn does nothing.

AS-3.11 **All / each / other players** (G20260605, B:Sri Lanka Frogmouth
20221109; AA p.10 "You are always included in all players"): in turn order
starting with the power's owner; each may decline ("may"); "other players"
start at the owner's left. **[DECISION] A23**: a WHEN PLAYED power that gives
other players something (Golden Pheasant, Ibisbill, Indian Peafowl, Crested
Ibis, Spoon-Billed Sandpiper) is offered yes/no to its owner (Q11, G20220326).

## AS-4. Bonus cards (bonus.json; AA p.3)

VP tiers are bonus.json's; Pellet Dissector is also printed on AR p.1.

| card | counts | points |
|---|---|---|
| Avian Theriogenologist | birds with eggs ≥ egg limit, limit > 0 (over-full counts, §AS-3.5) | 5–6: 4; 7+: 7 |
| Endangered Species Protector | birds with the bonus-card symbol (master.json column, every set) | 3 each |
| Forest / Grassland / Wetland Population Monitor | different nest types in that habitat; each star nest is any type or a fifth type; no nest counts nothing | 2–3: 3; 4: 5; 5: 8 |
| Forest / Grassland / Wetland Ranger | longest run of consecutive birds in that habitat with strictly ascending or strictly descending points | 3: 3; 4: 5; 5: 8 |
| Pellet Dissector | [fish] + [rodent] cached on your birds | 2–3: 3; 4+: 6 |
| Small Clutch Specialist | birds with egg limit ≤ 2 (master.json column = egg limit ≤ 2) | 5–7: 3; 8+: 7 |
| Winter Feeder | food in your personal supply (not cached, B:Winter Feeder 20250524) | 4–6: 4; 7+: 7 |

AS-4.1 Avian Theriogenologist: N:Asian Koel (over-full birds count); no egg
capacity never counts.
AS-4.2 Rangers: equal points break a run (B:Forest Ranger 20230615,
B:Grassland Ranger 20221106a); a sideways bird is one bird.
AS-4.3 Population Monitors: "for the birds that you played into the habitat"
(AA p.3); a sideways bird is one bird.

## AS-5. Power families

Encodings are in `src/data/powers.rs` (`asia_power`), run-time code in
`src/power_asia.rs`. All RULES-CORE §5 rules apply (optional powers, partial
gains, costs inside powers paid exactly with no 2-for-1, Q11 declines, E17
egg declines while an egg can hurt).

AS-5.1 **Food** (AA pp.4–5):
- Azure Tit: 1 of [invertebrate]/[seed]/[fruit] from the supply.
- Coppersmith Barbet ([invertebrate]/[fruit]), Great Spotted Woodpecker
  ([invertebrate]/[seed]): 1 die from the feeder, if any (reset when uniform,
  N:Coppersmith Barbet). Common Green Magpie ([invertebrate]/[rodent]): the
  same, and it may be cached here.
- Desert Wheatear ([grassland]), White-Browed Tit-Warbler ([forest]): roll any
  1 die per bird in that habitat with an egg (§AS-3.1); gain 1 food of a type
  rolled, whatever the number of dice (N:Desert Wheatear). **[DECISION]
  A27**: a nectar face (Oceania dice) may give [nectar].
- Olive-Backed Sunbird: each player in turn order from you may roll any 1 die
  and gain that food; a dual face gives one of its foods (N:Olive-Backed
  Sunbird).
- Graceful Prinia: discard 1 egg from any of your birds; then 1 [invertebrate].
- Scaly-Breasted Munia: 1 [seed] from the supply, or tuck 1 from the deck.
- Verditer Flycatcher: §AS-3.10.
- White-Crested Laughingthrush: tuck 1 card from hand; if you do, 1 die
  ([invertebrate]/[seed]/[fruit]) from the feeder.
- Himalayan Monal: all players gain 1 [seed]; you lay 1 egg on any bird (the
  egg declinable while an egg can hurt, E17).
- Eurasian Hoopoe (white): steal 1 [invertebrate] from each neighbour
  (§AS-3.4) who has one; each may gain 1 [wild]. **[DECISION] A24**: the
  power is offered yes/no (stealing affects the neighbours, Q11); the
  victims' [wild] is a self-only benefit, gained without a Stop (the type is
  a choice). Stealing is not gaining (E3).
- Eurasian Treecreeper ([forest]), Oriental Magpie-Robin ([grassland])
  (teal): per 3 eggs in that habitat, 1 [invertebrate] or [seed] from the
  supply, types may be mixed; up to 2 of them may be cached here
  (`CacheGain`: cached foods first, non-decreasing, then the rest).
- Gray Wagtail (teal): all 4 actions used (§AS-2.3): 2 [wild]. Nectar taken
  is discarded right after (B:Gray Wagtail 20250619).

AS-5.2 **Caching** (AA p.5): the birds cached on need no caching power, and
"each bird" is a maximum (N:Brown Shrike).
- Willow Tit: cache 1 [invertebrate]/[seed]/[fruit] die from the feeder here,
  if any (B:Willow Tit 20240706; not "gained").
- Brown Shrike: all players may cache 1 [invertebrate] from their supply on a
  [grassland] bird.
- Large-Billed Crow: cache 1 food from your supply on any bird; if you do, you
  may tuck 1 card from hand here. Cached [nectar] stays on the bird
  (B:Large-Billed Crow 20230514).
- Rook: cache 1 food from your supply here or tuck 1 card from hand here; if
  you do either, tuck 1 from the deck.
- House Crow (each bird in this row), Sri Lanka Blue-Magpie (each other bird)
  (teal): cache 1 food from your supply on each, as many as you like
  ([nectar] allowed, B:Sri Lanka Blue-Magpie 20221101).
- **[DECISION] A10**: cached food is worth 1 point wherever it is, so the
  player chooses only which foods (non-decreasing type); the engine places
  [seed] on a spendable-cache bird (Coal Tit, §EU-3.2) and [fish] on Great
  Cormorant when one is eligible, otherwise on a plain bird (Large-Billed
  Crow: on itself); as for Eurasian Magpie ([DECISION] E11). A bird that may
  move away (Blue Rock-Thrush, Spotted Dove, §AS-3.6) is used last.

AS-5.3 **Eggs** (AA pp.6–7):
- Common Tailorbird (yellow): a contiguous (orthogonally adjacent, N:Common
  Tailorbird) group of birds all of one nest type (star nests match every
  type) gets 1 egg each. **[DECISION] A14**: the player picks a nest type and
  then a group; a group that is part of a larger one, or whose birds with room
  are a subset of another group's, is never better at the game end and is not
  offered. Eggs laid then do not count for round 4's goal (B:Common
  Tailorbird 20231119a: goals score first).
- Asian Koel, Violet Cuckoo (pink, another player's lay-eggs action):
  §AS-3.5.
- Bearded Reedling (teal): 1 egg here per other bird in this column with an
  egg. Black Stork (teal): 1 egg on each bird directly left and right of it.
  Fire-Fronted Serin (teal): 1 egg here per bird to its left.
- Green Pheasant (all players lay 1), Rock Pigeon (all lay 1, you 1 more, on
  the same bird or not, N:Rock Pigeon), Golden Pheasant (white: all lay 2, you
  2 more, on any birds): eggs in slot order (they commute), laid without asking
  unless an egg can hurt (Q11, E17).
- Zebra Dove: all players may discard 1 [seed] from their supply to lay 1 egg
  on any bird (N:Zebra Dove).
- Red Junglefowl: if your birds hold fewer than 6 eggs, 1 egg here.
  Red-Vented Bulbul: if you have a [fruit] in your supply (not spent,
  N:Red-Vented Bulbul), 1 egg here.
- Crested Lark: discard 1 [seed], then 1 egg here. **[DECISION] A13**
  (revised): from the supply only. N:Crested Lark says the seed comes from the
  supply, not a cache; this bird-specific note beats the general Coal Tit
  rulings (B:Coal Tit 20200116, B:Eurasian Nuthatch 20201010b).
- Little Ringed Plover: discard 1 card from hand, then 1 egg here.
- Black Drongo ([grassland] bird), Red-Wattled Lapwing (predator): discard
  any number of tray cards, then refill the tray (B:Red-Wattled Lapwing
  20260520); if a discarded card qualifies, 1 egg here (N:Black Drongo: it must
  show the [grassland] icon). **[DECISION] A26**: at least 1 card (the offer
  is the decline), in ascending id (they commute).
- Satyr Tragopan: give 1 card from hand to another player; if you do, 2 eggs
  here. **[DECISION] A28**: allowed even with no room (it changes the other
  player's hand, so it is not a dominated path).
- Common Iora: 1 egg on another bird in this column.
- Desert Finch (white): 1 egg here per other bird in your [grassland].
  Asian Emerald Dove (white): 2 eggs on each other bird in this column.

AS-5.4 **Cards and flocking** (AA pp.8–9):
- Brambling (teal): draw 2 from the deck, then tuck 0–2 cards from hand
  (N:Brambling). Twite (teal): draw 2 from the deck, then tuck exactly 2
  (mandatory, N:Twite), as far as cards allow. Common Teal (teal): per 3 eggs
  in your [wetland] draw 1 from the deck; tuck up to 2. Cards tucked need not
  be the ones drawn.
- Mandarin Duck (teal): draw 5 from the deck; keep 1, tuck 1, give 1 to
  another player, discard the rest. Ruddy Shelduck (teal): keep 1, tuck 1,
  discard the rest. Every part is mandatory (N:Mandarin Duck). **[DECISION]
  A17**: in the order keep, tuck, give (they commute); the given card is known
  to giver and receiver ([DECISION] O12).
- Common Sandpiper (per [wetland] bird with an egg), Little Grebe (per bird in
  this column with an egg, itself included): draw that many (tray or deck,
  G20220429b), keep 1, discard the rest.
- Little Egret ([wetland]), Plumbeous Redstart ([invertebrate] or [seed] in
  the cost; [wild] does not count, N:Plumbeous Redstart): draw 1 from the deck;
  each other player draws 1 from the deck and keeps it only if it passes
  (B:Little Egret 20221125). **[DECISION] A21**: their card is shown to prove it
  (B:Plumbeous Redstart 20221207), so it is public in hand or in the discard.
- Yellow Bittern: take the card in the middle tray slot; nothing if it is
  empty (the tray never slides, N:Yellow Bittern).
- Sarus Crane: each player may discard 1 egg to draw 1 from the deck.
- Red Avadavat: give 1 card from hand to another player; if you do, draw 2.
  The given card is known to giver and receiver.
- Green Bee-Eater: tuck a tray bird whose cost shows [invertebrate] (the icon,
  not [wild]).
- Grandala: §AS-3.10, tuck 1 from the deck.
- Eurasian Coot (tuck up to 3), Baya Weaver (tuck up to 3; if at least 1, 1 egg
  here), Rosy Starling (tuck up to 3; if at least 1, 1 [invertebrate]): cards in
  ascending id.
- Ibisbill (white): all players draw 1 from the deck and gain 1
  [invertebrate]; you draw 1 more from the deck. Indian Peafowl (white): all
  draw 2 from the deck; your extra card from the tray or the deck
  (B:Indian Peafowl 20221123).
- Smew (white): draw 4 (tray or deck); tuck 2 of them (mandatory, N:Smew),
  keep 2. **[DECISION] A18**: the tucked cards are chosen in ascending id;
  with fewer cards drawn, as many as possible are tucked.
- Great Hornbill: all players may tuck a card from hand under a [forest] bird
  and/or cache 1 [fruit] from their supply on a [forest] bird. **[DECISION]
  A25**: the bird tucked under is chosen (it matters for "birds with tucked
  cards"); where the [fruit] goes does not matter (except that a bird that
  may move away is avoided, A10). With no card in hand, the [fruit] is still
  offered.
- Blue Rock-Thrush, Spotted Dove: §AS-3.6.

AS-5.5 **Hunting and fishing** (AA pp.10–11):
- Brahminy Kite (3 dice: [fish]/[rodent]), Forest Owlet (2:
  [invertebrate]/[rodent]), Purple Heron (2: [invertebrate]/[fish]),
  White-Throated Kingfisher (1: [invertebrate]/[fish]/[rodent]): §AS-3.2.
- Eurasian Kestrel (roll any 3: [rodent]), Rhinoceros Auklet (any 2: [fish]),
  Sri Lanka Frogmouth (any 1: [invertebrate]): cache 1 here if one shows (only
  1, N:Eurasian Kestrel). Auklet and Frogmouth then: all players, you
  included, may discard 1 card for 1 [fish] / [invertebrate], whatever the
  roll (B:Sri Lanka Frogmouth 20221109).
- Great Cormorant: you may move 1 cached [fish] from it to your supply (only
  if it has one, B:Great Cormorant 20230830; moved, not gained); then roll any
  2: [fish] caches 1 here.
- Stork-Billed Kingfisher: choose 1 die, roll it once per [wetland] bird; a
  [fish] gains 1 (only 1, N:Stork-Billed Kingfisher), which may be cached here.
- Eurasian Eagle-Owl, Eurasian Marsh-Harrier: §AS-3.3.
- Oriental Bay-Owl (teal): activate the brown powers of your other predator
  birds, in any order, each optional (N:Oriental Bay-Owl). They resolve as on
  a turn, but no pink power triggers (round end).
- Philippine Eagle (teal): roll all 5 dice; reroll any of them up to 2 times;
  with at least 3 [rodent] showing when you stop, draw 2 bonus cards and keep 1
  (mandatory, B:Philippine Eagle 20250928); then reset the feeder, whatever
  the roll (N:Philippine Eagle). **[DECISION] A16**: only "at least 3 [rodent]"
  matters and keeping a [rodent] never hurts, so rerolling every other die
  until 3 show (or the rerolls are used up) is never worse: the engine rolls
  that way, with no decision.

AS-5.6 **Bonus cards** (AA p.11):
- White-Headed Duck (white): draw 3 bonus cards, keep 1.
- Crested Ibis, Spoon-Billed Sandpiper (white): draw 2, keep 1; then each
  other player (from your left) may discard any 2 resources — food from the
  supply (not cached, B:Crested Ibis 20221210), eggs from their birds, cards
  from hand, mixed or not — to do the same. Discarded [nectar] goes to the
  [wetland] spent space (N:Crested Ibis). **[DECISION] A19**: the 2
  resources are chosen in a fixed order (food types, egg slots, card ids; they
  commute); Stop before the first declines; the payment is not offered when
  the bonus deck and discard are empty. The full power applies at game end too
  (B:Crested Ibis 20250225).
- Great Indian Bustard, Red-Crowned Crane (white): §AS-3.7.
- Greater Adjutant, Indian Vulture (yellow): §AS-3.8.

AS-5.7 **Other** (AA p.12):
- Rose-Ringed Parakeet (white): §AS-3.9.
- Common Myna: copy a brown power of a bird in the [grassland] of the player
  on your left, as if printed on the Myna (N:Common Myna); a copied mover may
  leave the [grassland] (B:Common Myna 20250319). **[DECISION] A7**: the
  copy-loop guard of [DECISION] O17 applies (a copy made by a copy power may
  not copy another copy power; repeat powers never target the Myna).
- Black-Naped Oriole (teal): all 4 actions used: gain 1 [wild], lay 1 egg on
  any bird, draw 1 from the deck, in that order.
- Small Minivet ([forest]; may ignore 1 [invertebrate] or 1 egg), Trumpeter
  Finch ([grassland]; 1 [seed] or 1 egg) (white): play another bird in that
  habitat, ignoring one of these in its cost; only the food named on the card
  (B:Small Minivet 20221226a overrides AA's [wild]). **[DECISION] A20**: the
  player chooses egg or food (`Frame::PlayIgnore`) only when both are
  possible and both change the cost; a "/" cost showing the named food is
  then free. The bird's WHEN PLAYED power and "plays a bird" pinks follow.

## AS-6. Engine notes

AS-6.1 **Hidden information.** No new hidden zone. Cards drawn for a choice
(Mandarin Duck family, Smew, Common Sandpiper family) use `GameState::drawn`
(private to `drawn_owner` unless taken from the tray); Eagle-Owl's cards are
public there; Little Egret's other players' cards and the cards of a bird
moved to another mat are public; a card given from hand is known to giver and
receiver (`Player::seen`); copied bonus cards and bonus cards scored by
Bustard are public (`bonus_public`).

AS-6.2 **Unchanged core.** Without the Asia bit the engine takes exactly the
same decisions, chance events and results as before (fuzz totals for core,
core + European, core + Oceania and core + European + Oceania are identical,
bit for bit).
