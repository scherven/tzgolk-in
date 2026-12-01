# Wingspan Oceania Expansion — engine specification

This layers on top of `RULES-CORE.md` (and composes with `RULES-EUROPEAN.md`):
every core rule still applies unless a rule here changes it. It covers the 95
Oceania birds, the 5 Oceania bonus cards, the 4 double-sided goal tiles,
nectar, the Oceania dice and player mats, game-end (yellow) powers, and the
other rules changes in the Oceania Expansion rulebook.

Markers, as in RULES-CORE.md:
- **[DECISION]**: an ambiguity resolved by the most rule-faithful reading;
  each one is logged in `DECISIONS-PENDING.md` (O1, O2, …) for the user's review.

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **OE**: `rulebooks/WS_OE_Rulebook_r9.pdf` (Oceania Expansion rulebook rev 9,
  printed page numbers; p.1 shows the player mat and dice, read from the PDF
  image at 1200 dpi)
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`
- **N:<bird>**: the bird's appendix note in `wingsearch/master.json` (from OE pp.5–11)
- **G<id>**: general ruling in `wingsearch/general.json`

Precedence is the core one: printed card > card ruling > rulebook/appendix >
general ruling. G20201116a: where the rulebook and the Oceania End of Round
Reference disagree, the reference wins (in rev 9 they agree).

---

## OC-1. Components and setup

OC-1.1 **Game option.** `Config::sets` bit `Set::Oceania`. The 95 Oceania
birds are shuffled into the deck with the others (OE p.1 setup 1). Without the
bit the game is exactly the core (or core + European) game.

OC-1.2 **Starting nectar.** Players keep cards and food as normal (nectar is
not one of the 5 starting foods); then every player gains 1 [nectar] (OE p.1
setup 3d). The engine adds it when the simultaneous keep choices are revealed
(`SetupDone`).

OC-1.3 **Bonus cards and goals.** The 5 Oceania bonus cards join the bonus
deck and the 4 Oceania goal tiles join the tiles (OE p.1 setup 2); setup draws
4 tiles from all in play, each with a random side up.

OC-1.4 **Dice.** The 5 Oceania dice replace the core dice (OE p.1 setup 3a).
Each die: invertebrate, fish, rodent, invertebrate/seed, nectar/fruit,
nectar/seed (`OCEANIA_DIE`). **[DECISION] O1**: the rulebook image shows the
nectar/fruit, nectar/seed and rodent faces; the other three are taken from the
component description and must be checked against a physical die. A dual face
gives either of its foods (one `Step::Die` per food) and is its own face for
"all dice show the same face" (RULES-CORE §6.3). Dice predators name fish or
rodent, each on 1 face of 6, so their odds are unchanged (§5.13).

OC-1.5 **Player mats.** The Oceania mats replace the core mats (OE p.1 setup
3b); see OC-3.

OC-1.6 **Flightless birds** (star wingspan; `BirdDef::wingspan == 0`): for any
power or bonus card with a wingspan condition the star wingspan is wild, and
separately for each use (OE p.3; G20231228, G20221013). They satisfy every
predator's wingspan test ("less than", and Wedge-Tailed Eagle's "over"), both
Large Bird Specialist and Passerine Specialist (master.json columns, checked
in `tests/data.rs`), and may take any value in a Data Analyst run (OC-6.1).
Budgerigar may treat a star bird as the smallest in the tray, or not
(B:Budgerigar 20231010).

OC-1.7 **Left and right.** Play goes clockwise, so the player to your left
is the next seat clockwise and the player to your right the previous one
(`power::neighbor`). With 2 players both are the opponent.

OC-1.8 **Adjacency** is orthogonal: the birds immediately left and right in
the row, and the birds immediately above or below (OE p.3; B:Pūkeko
20201008). Above/below means the rows next to it (forest–grassland,
grassland–wetland) on the same mat space. **[DECISION] O2**: a sideways
European bird is adjacent through both spaces it covers (`power::adjacent`).

OC-1.9 **Bonus keywords** (OE p.4): Photographer adds crimson, orange, pink,
rufous, silver, sulphur, tawny ("honey" is not a colour word, so the
European E1 decision is confirmed); Cartographer adds Australasian,
Australian, mallee, New Holland, North, Pacific, plains, sea, scrub, South;
Anatomist adds back, ear, foot, head, mouth, wattle. Qualification still
comes from the master.json columns; `tests/rules_oceania.rs` spot-checks them
(Mistletoebird's "toe" does not count, N:Mistletoebird). No core or European
bird changes qualification with these words (each one that matches already
qualified through the earlier lists), so the flags do not depend on the sets
in play.

OC-1.10 **Power colours.** Oceania adds yellow GAME END powers. The 95
birds: brown, white, 5 pink and 16 yellow (wingsearch `Color`; Budgerigar is
brown, B:Budgerigar 20220111).

## OC-2. Nectar

OC-2.1 **Nectar is wild** when paying food to play a bird, when using an
"any food" ([wild]) power, and when paying for a mat upgrade (OE p.2; G20220516).
- A bird's cost: a [nectar] token pays any food icon; a [nectar] icon must be
  paid with nectar (B:Grey Shrikethrush 20201205) or with the usual 2-for-1
  (OE p.2). Nectar is never one of the two tokens of a 2-for-1 ("you may not
  trade away nectar", OE p.3). `pay.rs` implements this when the food mask
  includes nectar.
- The [wild] icon always includes nectar (OE p.2), for gains too: Common
  Raven family, Green Heron's trade, "gain 1 [die]" from a nectar face,
  Black-Headed Gull's steal. **[DECISION] O3**: "choose a food type"
  (Bluethroat family) may choose nectar.

OC-2.2 **Unspent nectar** in a personal supply is discarded at the end of every
round, after the round-end powers and before the goal (OE p.2; End of Round
Reference step 2). Spent and cached nectar stay. **[DECISION] O25**: nectar gained during
the game-end powers (after the last discard) stays and counts for the
tie-break.

OC-2.3 **Spent nectar.** Nectar spent to play a bird, on an "any food" power,
or on a mat upgrade goes to the "spent nectar" space of a habitat
(`Player::spent_nectar`) (OE p.3):
- paying a bird's cost: the row the bird is played into;
- a mat upgrade: that action's row;
- a power: the row activated that turn. **[DECISION] O4**: the engine uses the
  row of the bird whose power it is (the activated row for brown powers; the
  played row for white powers); for powers outside the owner's turn (pink,
  round end, game end), the bird's own row.
- Rainbow Lorikeet names the [forest] space explicitly.
- Giving nectar to another player is not spending (B:Red-Winged Parrot
  20210101; G20210101).

OC-2.4 **Nectar majorities** at game end, per habitat: most spent nectar 5
points, second most 2; at least 1 nectar to qualify; ties add the points of
the places they occupy and share them, rounded down (OE p.3). Scored in
`score::nectar_points` as part of the final score (`Breakdown::nectar`).

OC-2.5 **Named foods.** A power that names a food is not satisfied by nectar
(OE p.2; G20220516): Canada Goose needs a [seed]; a power that looks for a
food in the feeder does not count nectar there; but a die showing
nectar/seed does give a [seed] to a [seed] power.

## OC-3. The Oceania player mat (OE p.1 image, p.3)

OC-3.1 **Mat table** (`data::OC_*`). The egg cost row is the core one.

| column c | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|
| forest dice | 1 | 2 | 2 | 2 | 3 | 4 |
| forest: discard 1 card → +1 die | yes | – | yes | yes | yes | – |
| grassland eggs | 1 | 2 | 2 | 2 | 3 | 4 |
| grassland: discard 1 card or 1 food → +1 egg | ×1 | – | ×1 | ×2 | ×1 | – |
| wetland cards | 1 | 2 | 2 | 2 | 3 | 4 |
| wetland: discard 1 egg or 1 [nectar] → +1 card | yes | – | yes | yes | yes | – |
| forest / wetland: discard 1 food → reset feeder / tray | – | yes | – | yes | – | – |

**[DECISION] O5**: read from the mat image on OE p.1; to be confirmed against
a printed mat. The grassland conversion's food is the [wild] icon (any food,
nectar included); the wetland's is the [nectar] icon only.

OC-3.2 **Reset.** In columns 2 and 4 (c = 1, 3) the forest and wetland rows let
the player discard any 1 food to reset the birdfeeder (reroll all 5 dice) or
the bird tray (discard the 3 cards and deal 3 new ones), before gaining
("use the actions in the order they are printed", OE p.3). Then the main gain,
then the bonus conversion(s), as in core.

OC-3.3 **Canonical orders and pruned paths** (DESIGN.md §3.1):
- the two grassland conversions of column 4 pay in non-decreasing order
  (food index, then card id): the payments commute;
- the conversions follow the core pruning (none after stopping the main gain
  early; none when nothing can be laid or drawn);
- **[DECISION] O6**: paying to reset a feeder whose dice all show one face is
  pruned (the free reset of RULES-CORE §6.3 does the same before the first
  die), and so is resetting the tray with no card left to refill it (the mat
  reset and Australian Shelduck family's tray reset alike: with deck and
  discard empty the reset only reshuffles the same cards back).

## OC-4. End of round and game end

OC-4.1 **End of round** (OE p.2; End of Round Reference; G20201116a):
1. Round-end (teal) powers, if playing with the European expansion (§EU-2.1).
2. Discard unused nectar (OC-2.2).
3. Score the end-of-round goal.
4. Remove all action cubes.
5. Discard and replace the tray.
6. After round 4: game-end powers (OC-4.2); otherwise pass the first-player token.

OC-4.2 **Game-end (yellow) powers** are used once, after all end-of-round
steps of round 4, so after the round-4 goal (OE p.3; B:Australian Magpie
20210823). A player with several uses them in any order (`YellowPick`, like
`TealPick`); each is optional (B:Kākāpō 20201005). Players go clockwise from
the player with the first-player token, who is round 4's first player
because the token is not passed after round 4 (B:Kākāpō 20250912). A bird
played by a game-end power may use its WHEN PLAYED and GAME END powers
(B:Gould's Finch 20260728): a yellow bird played then joins the player's
remaining game-end powers; other colours are not used (N:Gould's Finch).

OC-4.3 **No pink powers** trigger during the round-end or game-end steps
(OE p.3): the engine's `round_end` flag also covers the game end.

## OC-5. End-of-round goals (OE p.11)

OC-5.1 The 8 new goal sides (tiles paired as in goals.json):

| tile | side A | side B |
|---|---|---|
| 1 | cubes on "play a bird" this round | birds worth ≤ 3 points |
| 2 | birds with the beak pointing left | birds with the beak pointing right |
| 3 | [fruit] + [seed] in the food costs of your birds | [invertebrate] in the food costs of your birds |
| 4 | [rodent] + [fish] in the food costs of your birds | no goal |

- Food in cost: count the goal's food icons in the printed costs of played
  birds; a "/" cost counts as one food at most; [wild] and [nectar] icons
  never count (OE p.11). **[DECISION] O7**: a "/" cost with one of the goal's
  foods counts 1, whichever was paid.
- Beak: wingsearch `Beak direction`; Common Loon counts for both; Great
  Crested Grebe counts once, left; birds facing forward count for neither
  (OE p.11; B:Wrybill 20220903: left).
- Cubes on "play a bird": cubes placed there this round (they stay until
  step 4, §EU-2.2).
- No goal: nobody scores; every player keeps the cube, so every later round
  has 1 more turn than usual (`engine::turns_in_round`).

OC-5.2 **Counts double** (§EU-5.2) applies to the new goals that count birds
(beak left/right, birds worth ≤ 3), not to cubes or food icons.
**[DECISION] O8.** The blue side scores 1 per item, max 5, as for every goal.

## OC-6. Bonus cards (bonus.json; OE p.4)

OC-6.1 **Forest / Grassland / Wetland Data Analyst**: the longest run of
consecutive birds in that habitat whose wingspans are ascending or
descending; equal wingspans may repeat (B:Wetland Data Analyst 20201229);
star wingspans are wild; only one run scores (B:… 20201204). 3 birds: 3
points; 4: 5; 5: 8 (`BonusVp::Tiered3`). A sideways bird is one bird.

OC-6.2 **Mechanical Engineer**: complete sets of the 4 nest types (bowl,
cavity, ground, platform) among your birds; a star nest stands for one type
in one set; a bird with no nest counts for nothing. 1 set: 3 points; 2 or
more: 8 (only one tier scores, B:Mechanical Engineer 20201227).

OC-6.3 **Site Selection Expert**: per mat column, 2 birds with the same nest
type score 1 point, 3 score 3 (one type per column, columns independent); a
star nest is wild but counts once in a column; no nest counts nothing
(B:Site Selection Expert 20210107). A sideways bird is in both of its
columns, its star nest independently in each (B:… 20201011).

## OC-7. Power families

Each family lists its birds; encodings are in `src/data/powers.rs`
(`oceania_power`), run-time code in `src/power_oceania.rs`. All RULES-CORE §5
rules apply (optional powers, partial gains, costs inside powers paid
exactly with no 2-for-1, Q11 declines).
- **[DECISION] O22** (revised): eggs a power lets another player lay on
  their own birds may always be declined where the card or a ruling grants
  the choice: Brolga (B:Brolga 20221121, "may decline") and Noisy Miner
  (printed "may lay"). Princess Stephanie's Astrapia ("you both lay 1") stays
  as Q11 rules for the core "all players lay" powers: forced, except that
  every power-driven egg may be declined while an egg can hurt
  (RULES-EUROPEAN §EU-3.7, [DECISION] E17).
- **[DECISION] O28** (Q11: offer a decline where using a power can affect
  others): Masked Lapwing's WHEN PLAYED power is offered yes/no (its reset
  rerolls the shared feeder); Red Wattlebird's [nectar] is offered when
  another player has an unused Spangled Drongo that the gain would open;
  Welcome Swallow's deck tucks are always offered (revised): like European
  Goldfinch's (RULES-EUROPEAN [DECISION] E18) they shrink the shared deck and
  may open another player's "another player tucks" pink. Masked Lapwing may
  take a [nectar] dual die for its other food only while another player has
  an unused Spangled Drongo (gaining [nectar] would open it). Spangled
  Drongo's own [nectar] is offered under the same rule, which never applies
  in practice (the deck has one Drongo). Australasian Pipit (yellow) needs no
  offer: no pink fires during the game end, and the yellow pick is its
  decline.
- **[DECISION] O23**: "any number" discards are capped by what their effect
  can use (eggs: room on the bird; cards: cards left anywhere; tucks: cards
  in deck and discard; bonus cards: the bonus deck and discard), as paying
  for nothing is dominated.

OC-7.1 **Food powers** (OE p.5–6):
- Silvereye (all players gain 1 [nectar]); Eastern Rosella (all gain 1
  [nectar], you also 1 [seed]); Many-Colored Fruit-Dove (all gain 1 [fruit],
  you 1 more).
- Count Raggi's Bird-of-Paradise ([fruit]), Eastern Whipbird ([seed]),
  Lewin's Honeyeater ([nectar]), Regent Bowerbird ([invertebrate]): choose 1
  other player; you both gain 1 from the supply.
- Rufous-Banded Honeyeater: discard 1 [invertebrate] to gain 1 [nectar].
  Mistletoebird: gain 1 [fruit], or discard 1 [fruit] for 1 [nectar].
  Korimako: discard any number of [rodent] (from the supply, B:Korimako
  20210117/20230109) for that many [nectar].
- New Holland Honeyeater: 1 [nectar] die from the feeder, if any (the
  usual reset when uniform applies, N:New Holland Honeyeater).
- Kererū (left, [nectar]), Pesquet's Parrot (right, [nectar]), Red-Capped Robin
  (left, [invertebrate]), Red-Necked Avocet (left or right, [invertebrate]):
  if that neighbour has the food in their personal supply, gain 1 from the
  general supply. South Island Robin (right, [invertebrate]) caches it here.
  Not offered when the condition fails.
- Emu: gain all [seed] in the feeder (dual dice count; RULES-CORE §5.18 and Q7:
  one reset first if uniform); keep half rounded up; the rest must go to the
  other players (N:Emu; B:Emu 20201010). **[DECISION] O9**: the owner gives
  the tokens one at a time in non-decreasing seat order (they commute).
- Rainbow Lorikeet: 1 [nectar] to the forest spent space, then gain 2 dice.
- Red Wattlebird (white): 1 [nectar] per bird in your forest with wingspan
  under 49 cm (star counts; it is 49 cm itself).
- Masked Lapwing (white): reset the feeder, then gain 1 of each food type
  shown; a dual die gives both its types; at most 1 per type; dice are removed
  as food is gained; no reroll during the power (N:Masked Lapwing; B:20220824).
  **[DECISION] O10**: the player takes dice one at a time, each adding at
  least one new type, and may stop; a refill (feeder emptied) ends the power.
  The [nectar] half of a dual die may be declined when a Spangled Drongo
  would fire (O28, `Step::Die(face, other food)`).
- Lesser Frigatebird: every player, in turn order from you (G20260605), may
  discard 1 egg from one of their wetland birds to gain 1 [wild].
- Spangled Drongo (pink): when another player gains [nectar] in any way, gain
  1 [nectar] (B:Spangled Drongo 20241228, 20220509, 20230722; receiving
  nectar from Red-Winged Parrot counts, B:Red-Winged Parrot 20201206). Never on
  the owner's turn (B:20220605). **[DECISION] O11**: like the European tuck
  pinks (§EU-3.4), the window opens when the power that gained has finished
  (`GameState::pending_nectar`); a steal is not a gain (E3).
- Australian Owlet-Nightjar ([invertebrate]) and Sacred Kingfisher
  ([invertebrate], [fish] or [rodent]) (pink): another player's gain-food
  action; the die is gained at the end of that turn (§EU-3.4). The
  Kingfisher's gain is a predator success (B:Sacred Kingfisher 20241223),
  which opens "predator succeeded" pinks of everyone but its owner and the
  active player ([DECISION] O27: the owner's own pinks need "another
  player's" predator).

OC-7.2 **Card-drawing powers** (OE p.6):
- Brolga: choose 1 other player; they lay 1 egg, you draw 2 (tray or deck)
  either way (N:Brolga). Australasian Shoveler: you both draw 1 from the deck.
- Pink-Eared Duck, Green Pygmy-Goose: draw 2 from the deck; keep 1, give the
  other to another player. **[DECISION] O12**: the given card is known to the
  giver and the receiver only (`Player::seen` of the giver).
- Kelp Gull: discard any number of [wild] to draw that many (one decision:
  all discards, then the draws).
- Australian Shelduck ([cavity]), Musk Duck ([ground]), Royal Spoonbill
  ([platform]), Willie-Wagtail ([bowl]): take 1 tray card with that nest or a
  star nest, after optionally resetting or refilling the tray once
  (N:Australian Shelduck; B:Australian Shelduck 20210123; B:Willie-Wagtail
  20231112). The tray refills at the end of the turn as usual.

OC-7.3 **Egg powers** (OE p.7):
- Horsfield's Bronze-Cuckoo (pink): another player's lay-eggs action; lay 1
  egg on one of your birds with wingspan under 30 cm (star counts).
  Pheasant Coucal (pink): lay 1 egg on this bird (automatic; offered while an
  egg can hurt, RULES-EUROPEAN §EU-3.7).
- Princess Stephanie's Astrapia: choose 1 other player; you both lay 1 egg.
- Horsfield's Bushlark: discard 1 [seed] to lay up to 2 eggs here.
  Peaceful Dove: discard any number of [seed], 1 egg here each. Stubble Quail
  (white): discard up to 6 [wild], 1 egg here each.
- Pūkeko: lay 1 egg on an adjacent bird (OC-1.8).
- White-Breasted Woodswallow (white, [grassland]), Spotless Crake (yellow,
  [wetland]): 1 egg on each bird in that row, itself included.
- Pacific Black Duck (yellow): 1 egg here per 2 eggs in your wetland, rounded
  down, egg limit applies (N:Pacific Black Duck).
- Little Pied Cormorant ([platform]), Malleefowl, Orange-Footed Scrubfowl
  ([ground]), Red-Backed Fairywren (star only) (yellow): 1 egg on each of your
  birds with that nest, itself included; star nests count (N:…).
- Black Swan (over 100 cm), Splendid Fairywren (under 30 cm) (yellow): 1 egg
  on each bird with that wingspan, itself included; star wingspans count for
  both (N:Black Swan).
- Egg limits always apply (B:Spotless Crake 20220130).

OC-7.4 **Flocking powers** (OE p.8):
- Galah: choose 1 other player; they reset the feeder and gain a [seed] if
  there is one; you tuck 2 from the deck either way (B:Galah 20240115).
  **[DECISION] O13** (re-examined): "gain a [seed], if there is one" makes the
  gain conditional on a die, not compulsory; as for every feeder gain, taking
  the die changes the feeder for the others, so the chosen player may decline
  it (Q11). Kept.
- Crimson Chat: discard 1 [wild] (nectar allowed, B:Crimson Chat 20250709) to
  tuck 1 from the deck. Cockatiel: discard 1 [seed] to tuck any tray card
  (N:Cockatiel).
- Australian Zebra Finch: if the player to your right has a [seed] in their
  supply, tuck 1 from the deck.
- Sulphur-Crested Cockatoo ([nectar]), Major Mitchell's Cockatoo ([seed]):
  tuck 1 from hand; if you do, all players gain 1.
- Noisy Miner: tuck 1 from hand; if you do, lay up to 2 eggs here, and every
  other player (turn order from your left) lays 1 egg.
- Budgerigar: tuck the smallest tray bird (ties: your choice; OC-1.6).
- Maned Duck: tuck up to 3 from hand; if at least 1, gain 1 [seed] (only 1,
  N:Maned Duck).
- Australasian Pipit (yellow, [grassland]), Welcome Swallow (white, its own
  habitat): tuck 1 from the deck behind each bird in the row, itself included.
- Blyth's Hornbill (white): discard all eggs from 1 of your cavity (or star,
  B:Blyth's Hornbill 20211213) birds; tuck twice that many from the deck.
  **[DECISION] O14**: the power has a cost, so it is offered with a Stop.
- Black Noddy: reset the feeder, gain all [fish]; you may discard any of them
  to tuck that many from the deck instead. The power's own reset is the only
  one (as §EU-3.6).
- Grey Teal: look at 3 from the deck; keep 1 bird that can live in a wetland
  (in hand or tucked here), discard the others. Australian Ibis: shuffle the
  discard pile and draw 2 from it; tuck 1 or take it, discard the other
  (N:Australian Ibis). The discard pile is public, so the 2 drawn cards are
  known to everyone by elimination ([DECISION] O15).

OC-7.5 **Hunting and fishing powers** (OE p.9). A predator succeeds when its
power gains, tucks or caches what it hunted, as the power defines; a food
gained from the feeder by a predator power is a success even when it is not
cached (B:Laughing Kookaburra; B:Sacred Kingfisher 20241223). Results are
automatic once the power runs (RULES-CORE Q5); pinks open when the power has
finished.
- Little Penguin: draw and discard 5 from the deck (face up); cache 1 [fish]
  per [fish] icon in their costs. Success if it cached any.
- Rufous Owl: tuck a tray card with wingspan under 75 cm (star counts).
- Rufous Night-Heron (can live in wetland), Brown Falcon (cost shows
  [invertebrate] or [rodent]; [wild] does not count, B:Brown Falcon 20241229),
  Wedge-Tailed Eagle (over 65 cm; B:20210805), Grey Butcherbird (under 40 cm):
  look at the top card; if it passes, tuck it (and the Eagle and Butcherbird
  cache 1 [rodent]); otherwise discard it. Revealed to all (Q8).
- Black-Shouldered Kite: reset the feeder, gain 1 [rodent] if any; you may
  give it to another player, who must accept (B:20210624), to lay up to 3
  eggs here (B:20230321). **[DECISION] O24**: giving is offered even with no
  room on the Kite (it changes another player's food, so it is not pruned).
- Grey Shrikethrush ([rodent]), White-Faced Heron ([fish]): reset, gain all,
  cache any of them here (N:White-Faced Heron).
- Tawny Frogmouth ([invertebrate] or [rodent]), White-Bellied Sea-Eagle
  ([fish] or [rodent]): reset, then 1 of those dice if any, cached here.
  Laughing Kookaburra: reset, then 1 [invertebrate], [fish] or [rodent].
  The usual "reset when uniform" before taking a die still applies
  ([DECISION] O16, as §EU-3.6). Tawny Frogmouth's card says "cache … from the
  birdfeeder", so its food is not "gained" for European Robin (§EU-3.3).

OC-7.6 **Bonus-card powers** (OE p.10):
- North Island Brown Kiwi (white): discard a bonus card; if you do, draw 4,
  keep 2 (B:20251006: all or nothing).
- Plains-Wanderer (white): 1 bonus card per grassland bird, itself included
  (B:Plains-Wanderer 20210306); keep 1.
- Kea (white): draw 1 bonus card, look at it, then discard any number of
  [wild] for that many more (one decision, B:Kea 20220820/20230329); keep 1 of
  all of them (B:20210403).
- Abbott's Booby (white): draw 3 into your hand, then discard any 2 from it.
- Wrybill (white): keep 1 card of the bonus discard pile. It stays known to
  everyone (`GameState::bonus_public`; Q9).
- Kākāpō (yellow): draw 4, keep 1.
- Discarded bonus cards are public (Q9); kept ones follow §8.4.

OC-7.7 **Copy powers** (OE p.10): Superb Lyrebird (right), Tūī (left): copy a
brown power of a bird in that neighbour's forest, run as if printed on the
copying bird (B:Superb Lyrebird 20240110): eggs, caches and tucks land on
the copier, "this habitat" is the copier's. Copying a predator power that
succeeds is a predator success (B:20210119a). A copied mover may move the
copier even into a habitat it cannot live in (B:20201116b). The two may copy
each other's copy power (B:20210417b). **[DECISION] O17** loop guard: a copy
made by a copy power may not copy another copy power, and a repeat power
(Q6) may not target a copy power. **[DECISION] O18** not modelled: seed a
copy caches with Coal Tit's power on the copier is not spendable (the card
keeps that ability until the end of the turn, B:20210199b).

OC-7.8 **Other powers** (OE p.10–11):
- Red-Winged Parrot: give 1 [nectar] from your supply to another player (not
  spent); if you do, lay 2 eggs here (as room allows; offered only with
  room, [DECISION] O26) or gain 2 dice.
- Australian Raven (up to 5 [wild]), Crested Pigeon (up to 8 [seed])
  (yellow): cache from your supply on this bird. **[DECISION] O19**: the
  player picks the foods (non-decreasing type) and may stop at any point.
- Australian Magpie (yellow): discard 1 egg from each other bird in this row
  and this column that has one; cache 2 [seed] here per egg. **[DECISION]
  O20**: all or nothing (the game-end pick is the decline).

OC-7.9 **Southern Cassowary** (white): instead of a normal placement, it may
replace one of your forest birds (even in a full row), paying its food cost
but no egg cost; the replaced bird is discarded with its eggs, cached food
and tucked cards (N:Southern Cassowary; B:20201010); then lay 4 eggs on it and
gain 2 [fruit]. Played normally into an empty space it pays its egg cost and
gets nothing. This counts as playing a bird in the forest (pinks). It is
also available to "play another bird" powers. **[DECISION] O21**: the engine
does not track which tucked card is behind which bird, so the discarded
bird's tucked cards leave play (`GameState::tucked_lost`) instead of joining
the discard pile; a replaced sideways bird leaves the Cassowary sideways.

OC-7.10 **Play another bird** (OE p.10):
- Australian Reed Warbler ([wetland]), Golden-Headed Cisticola ([grassland]),
  Grey Warbler ([forest]) (white): play another bird in that habitat, egg cost
  reduced by 1 (`PlaySrc::ExtraDisc`).
- Gould's Finch (yellow): play a bird at its normal food and egg cost.
  Grey-Headed Mannikin (yellow): normal food cost, 1 egg less. No open space:
  no play (B:20210321a). Nectar has already been discarded; 2-for-1 may pay a
  nectar cost (N:Grey-Headed Mannikin; B:20220605a).
- Magpie-Lark (yellow): discard 2 eggs from your forest; if you do, play a
  bird in your grassland at its food cost, ignoring its egg cost. The eggs go
  in slot order (they commute); paying is pruned unless a play can follow.
- The played bird's WHEN PLAYED power is used, and a GAME END power joins
  the remaining ones (OC-4.2); no pinks (OC-4.3).

## OC-8. Engine notes

OC-8.1 **Hidden information.** New zones and knowledge:
- cards looked at by Grey Teal or drawn by Pink-Eared Duck are held in
  `GameState::drawn`, private to `drawn_owner`; frames never name a hidden
  card (the chosen card waits alone in `drawn`), so `determinize` stays
  consistent;
- a given card is in the giver's `seen` (excluded from what they resample);
  `determinize` never carries `seen` onto deck positions;
- Australian Ibis's cards are public (`held_public`);
- bonus cards taken by Wrybill are public (`bonus_public`, excluded from
  `hidden_bonus`); bonus cards drawn to keep are private (`bonus_limbo`,
  `bonus_seen`).

OC-8.2 **Unchanged core.** Without the Oceania bit the engine takes exactly
the same decisions, chance events and results as before (fuzz totals for
core and core+European are identical, bit for bit). With it: nectar is a
sixth food (`Config::food_mask`), the dice are `OCEANIA_DIE`, and the mat is
`OC_*`.
