# Wingspan fan-designed promo packs — engine specification

This layers on top of `RULES-CORE.md` and composes with `RULES-EUROPEAN.md`,
`RULES-OCEANIA.md`, `RULES-ASIA.md` and `RULES-AMERICAS.md`: every rule there
still applies unless a rule here changes it. It covers the six fan-designed
promo packs published by Stonemaier — Birds of the U.S.A. (promoUS), Birds of
Canada (promoCA), British Birds (promoUK), Birds of New Zealand (promoNZ),
Birds of Continental Europe (promoEurope) and Additional Asian Avians
(promoAsia) — 25 birds each, 150 in all. The packs add no goals, bonus cards
or components: only birds, a few clarifications, and the mechanics their
powers introduce.

Markers, as in RULES-CORE.md:
- **[DECISION]**: an ambiguity resolved by the most rule-faithful reading;
  each one is logged in `DECISIONS-PENDING.md` (P1, P2, …).

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **US / CA / UK / NZ / EU / AA**: the pack rules sheets
  `rulebooks/WS-Fan_Rules_{USA_r4, Canada_r4, UK_r3, NZ_r4, Europe_r5, AsianAvians_r5}.pdf`
  (printed page numbers).
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`.
- **G<id>**: general ruling in `wingsearch/general.json`.

Precedence is the core one: printed card > card ruling > rules sheet >
general ruling.

---

## PR-1. Components and setup

PR-1.1 **Game options.** Each pack is its own `Config::sets` bit
(`Set::PromoUs`, `PromoCa`, `PromoUk`, `PromoNz`, `PromoEurope`, `PromoAsia`;
`--sets promo-us,…`, `promos` = all six, `all` = every set). Its 25 birds
(master.json `Set`) are shuffled into the deck. [DECISION] P1: one bit per
pack, as the sheets present them; nothing else changes with a pack.

PR-1.2 **No pack needs another set.** [DECISION] P2. The sheets say so for
the cases that come up: a power or cost naming [nectar] works without nectar
(CA p.2 Rock Ptarmigan, NZ p.1–2 North Island Kōkako and Stitchbird, AA p.3
Purple Sunbird): without Oceania or Americas no [nectar] can be gained, and a
"/" cost is paid with one of its other foods. Teal (round end) and yellow
(game end) powers are explained "in the Wingspan Asia rulebook" (US p.3, CA
p.3, UK p.3, NZ p.5, EU p.1, AA p.3–4): any game with a promo pack has the
round-end and game-end power phases (`Config::game_end_powers`).
Mechanics borrowed from other sets (action cubes per row, star wingspans,
spendable caches, "roll any die") work without those sets.

PR-1.3 **Round end and game end.** As RULES-EUROPEAN §EU-2.1 (teal: round end,
before the goal) and RULES-OCEANIA §OC-4 (yellow: game end, from the round-4
first player). A bird played during the game end (Dovekie, Yellow-Eyed
Penguin) uses its own WHEN PLAYED and GAME END powers (B:Dovekie 20260728,
B:Yellow-Eyed Penguin 20260728, CA p.1, NZ p.2–3).

PR-1.4 **Bonus card terms.** The new Anatomist / Cartographer / Photographer
terms of each sheet (US p.1, CA p.1, UK p.1, NZ p.1, EU p.1, AA p.1) are
master.json's columns for the promo birds. With Additional Asian Avians in the
game, Coppersmith Barbet qualifies for Photographer ("copper", AA p.1, which
overrides the Asia appendix; `score::bonus_count_in`). Blackpoll Warbler does
not count for Anatomist (B:Blackpoll Warbler 20251210). The NZ birds count
by their English names only (NZ p.5).

PR-1.5 **Historian.** UK p.2, EU p.2 and AA p.5 "recommend removing" Historian.
[DECISION] P3: a recommendation, not a rule: kept.

PR-1.6 **Flightless birds** (star wingspan, NZ p.3) are wild for wingspan
conditions, as RULES-OCEANIA §OC-1.6 already implements.

PR-1.7 **Beak clarifications** (American Wigeon, Great Spotted Kiwi: both;
Prairie Falcon, Western Screech-Owl, Great Grey Owl, Greater Scaup, Tawny Owl:
neither; South Island Saddleback, Stitchbird, Indian Paradise Flycatcher:
left; Great Eared Nightjar: left and neither) are master.json's beak column.

## PR-2. Mechanics the powers introduce

PR-2.1 **Playing birds from powers.** A power's play is optional (`PlaySrc`):
- "play an additional bird in [habitat]" and then an effect
  (`PlaySrc::Plus`): Brown Creeper may activate the new bird's brown power;
  Blackpoll Warbler draws 1 bonus card; Garden Warbler lays 1 egg on both
  birds, after the new bird's WHEN PLAYED power (B:Garden Warbler 20260324;
  [DECISION] P28: on Garden Warbler only if it is still on the mat);
  South Island Saddleback caches the food spent ([DECISION] P17: not
  [nectar], which scores on the spent-nectar space);
- from the tray, paying its costs (Black-Capped Chickadee, `PlaySrc::Tray`);
- for free from the cards just drawn (`PlaySrc::Drawn`: no food, no eggs;
  Dovekie, Yellow-Eyed Penguin, B:Yellow-Eyed Penguin 20260124: a "paid cost"
  power such as Bonelli's Eagle's does nothing). The rest are discarded.

PR-2.2 **Cards put back on top of the deck** (Greater Scaup, Gyrfalcon, NZ
Dabchick, Demoiselle Crane). The deck has no order (DESIGN §2), except for
`GameState::deck_top`: up to 6 known cards, top first. Whoever put a card
there knows it (`Player::seen`); the next deck draws take them in order (the
draw is a one-outcome chance event). For everyone else they are ordinary
hidden deck cards (`determinize`). "In either / any order": the player
chooses, top first (`XFrame::TopOrder`). [DECISION] P13: past 6 known cards
the deepest one is forgotten (it stays in the deck, its position unknown).

PR-2.3 **Revealed draws.** "Draw and discard", "draw … if it has …" and
"look at" powers show the card to everyone (as hunted cards, Q8;
`DrawDest::Reveal`): Acadian Flycatcher, Ruddy Turnstone, Fernbird,
Stitchbird, Spotless Starling, Great Grey Owl, Great Eared Nightjar (forest
icon, whatever else it shows: B:Great Eared Nightjar 20260209), Luzon
Bleeding-Heart, NZ Scaup (as RULES-AMERICAS §AM-6.3). A card a power keeps
stays publicly known in the hand.

PR-2.4 **The top of the discard pile** (Common Crane, Ivory Gull, European
Herring Gull). The discard pile is a set; `GameState::discard_top` keeps the
4 most recent discards, and the top is the newest still in the pile.
[DECISION] P4: several cards discarded at once go highest id last (on top).
After a shuffle of the pile (Variable Oystercatcher) or once those cards are
gone, the top is unknown: a chance event (`Frame::RevealTop`, uniform over
the pile) reveals it when a power needs it ([DECISION] P6).

PR-2.5 **Rolling dice.** "Roll any 1 die" takes a die from inside or outside
the feeder; it is rolled and stays outside (US p.1, CA p.2; as RULES-ASIA
§AS-3.1). Black-and-White Warbler gains the food shown or the food of the
opposite face: [DECISION] P5 (provisional: the dice layout is in no source):
invertebrate–fish, seed–rodent, fruit–invertebrate/seed (core die);
nectar/fruit–nectar/seed (Oceania). Piping Plover rolls up to 3 times and
stops at the first [inv]. Tufted Puffin rolls the same dice 3 times and caches
every [fish] (B:Tufted Puffin 20251123). Western Screech-Owl rerolls the
feeder's dice (a reset, B:Laughing Gull 20251202), caches 1 [inv] and/or 1
[rodent] shown, then resets the feeder; it may not reset first
(B:Western Screech-Owl 20251105).

PR-2.6 **Spendable caches.**
- Pine Grosbeak: [seed] cached on it, at any time (as Coal Tit, RULES-EUROPEAN
  §EU-3.2, with the [DECISION] E4 source choice).
- Great Spotted Kiwi: [inv] cached on it while it holds an egg. [DECISION]
  P16: with the NZ pack a bird's food is paid before its eggs (one payment),
  so the Kiwi's last egg can pay the egg cost after its [inv] paid the food.
- Ivory Gull: its food pays bird-power costs, never a bird's cost
  (B:Ivory Gull 20260128, 20260210).
- Rock Ptarmigan: cached food pays a bird's cost as any food but [nectar]
  (`pay::payments_w`).
[DECISION] P15: these caches pay only after the supply runs out; no choice of
source is offered (only Coal Tit's E4 choice remains).

PR-2.7 **Alpine Swift.** Played with the "play a bird" action, its cube moves
to the Swift's habitat, whose action follows (with that row's brown powers and
pink windows, and the pinks of "play a bird" too); played by another power it
does nothing (EU p.2).

PR-2.8 **Copying and activating.** Brown Thrasher (a tray card, after an
optional reset or refill), Spotless Starling (the revealed card), Greater
Racket-Tailed Drongo (the tucked hand card) copy a brown power as if printed
on themselves; Phainopepla activates an adjacent bird's brown power
(orthogonal: US p.2); Yellow-Billed Magpie activates its owner's brown
predator powers. As RULES-OCEANIA [DECISION] O17 and Q6, none of them targets a
repeat or copy power. [DECISION] P21: "you may copy" is a Yes/No after the
discard or tuck. Marsh Warbler copies a GAME END power of its owner's other
birds or a neighbour's (not Western Yellow Wagtail's scoring rule, not
another Marsh Warbler: [DECISION] P23).

## PR-3. Bonus cards and goals

PR-3.1 **Shared bonus cards** (Lesser Prairie-Chicken). The revealed card
(`GameState::shared_bonus`, public) scores for every player at game end; it
belongs to no one: not copied, not discarded (US p.2).

PR-3.2 **Western Yellow Wagtail** counts twice for bonus cards scored at or
after the game end (UK p.1): for cards that count birds with a quality
(master.json flags, eggs, tucked cards, full nests), and for Ecologist its
habitat holds one more bird (B:Western Yellow Wagtail 20260716). [DECISION]
P10: cards that score structures (columns, runs, sets, nest types) or food
are unchanged. Scored before the game end (Black Rosy Finch, Bengal
Florican, Asia's Great Indian Bustard): not doubled.

PR-3.3 **Daurian Jackdaw** caches the round's goal tile: 1 point as cached
food, not food for powers or pinks; the round scores no goal; later rounds
have 1 more turn each (AA p.2, as Oceania's "no goal" tile: `turns_in_round`
counts "no goal" rounds). A second Jackdaw (or a copy) the same round caches
nothing; caching Oceania's "no goal" tile gives the point but no turn.

PR-3.4 **Giving bonus cards** (Western Capercaillie, Black Robin, Magenta
Petrel): the giver keeps knowing the card while it is in another hand
(`Player::gave_bonus`, `determinize`). Black Robin: starting with its owner,
each player passes 1 bonus card to the player on their left; then the owner
discards 1 ([DECISION] P32).

PR-3.5 **Scoring a bonus card now** (Black Rosy Finch: eggs; Bengal Florican:
[seed]) uses its current count for the owner, then it is discarded.

## PR-4. Pink powers

PR-4.1 **New triggers**, each opened at the next power boundary like the tuck
windows (RULES-EUROPEAN §EU-3.4), never during round or game end:
- another player caches food, for any reason (Boat-Tailed Grackle,
  Black-and-Yellow Broadbill; every cache goes through `power::add_cache`);
- another player gains [seed] / [invertebrate] (Eurasian Blue Tit, Song Thrush);
- another player draws a bonus card (Eurasian Skylark);
- another player tucks behind a flocking bird (Merlin: tucks behind flocking
  birds since the last window, [DECISION] P34);
- another player resets the feeder (Laughing Gull, Weka; RULES-AMERICAS
  §AM-6.10's windows, also without Americas);
- another player takes the draw-cards action (Tundra Swan, Indian Courser);
- another player plays a bird with a star nest / a 3-food cost / a WHEN
  PLAYED power (Ovenbird, Black-Necked Grebe, Eurasian Wren), or in
  [grassland] (Sharp-Tailed Grouse).
"At the end of their turn" effects resolve with the other end-of-turn pinks
(§EU-3.4). Q11: a pink is offered (not automatic) when declining can affect
others.

PR-4.2 **California Scrub-Jay**: "upgrading an action" is any paid optional mat
benefit, the Oceania reset included (US p.2, B:California Scrub-Jay
20260217). Food: 1 of that type cached from the supply; egg: 1 egg laid here;
card: that card tucked here ([DECISION] P12: only the first Scrub-Jay in turn
order gets it).

## PR-5. Not implemented

- Automa rules (none of the engine's modes use Automa).
- The physical dice layout (P5 is provisional).

## PR-6. Powers by family

Encodings: `data::powers::promo_power`; run time: `src/power_promos.rs`.
Rulings and sheet notes cited per bird.

PR-6.1 **Revealed and kept draws**: Acadian Flycatcher, Ruddy Turnstone,
Fernbird, Stitchbird, Spotless Starling, Great Grey Owl, Great Eared Nightjar,
Luzon Bleeding-Heart, NZ Scaup, Purple Finch, Northern Pintail, Greater Scaup,
Gyrfalcon, NZ Dabchick, Demoiselle Crane, Common Snipe, Surfbird, Virginia
Rail, Eurasian Wigeon, Blue-Winged Teal, Common Eider, Paradise Shelduck,
Canada Warbler, Indian Paradise Flycatcher (all players gain, lay, draw; the
owner again, automatically: [DECISION] P31).

PR-6.2 **Tucking**: American Wigeon ([DECISION] P8: each player from the owner
may tuck; the owner's deck tuck only if it tucked), Harlequin Duck, Prairie
Falcon ([DECISION] P24: tray card or feeder [rodent], chosen), Greater
Spotted Eagle ([DECISION] P20: a star wingspan adds 0), Whooper Swan, Sand
Martin, Manx Shearwater, Common Murre, Pinktail, Willow Warbler ([DECISION]
P42: the other player with most forest cubes, as E2), European Serin
(B:European Serin 20251108a: all food, at least 1), Brahminy Starling,
European Golden Plover, European Shag, Red-Crowned Parakeet, European Herring
Gull, Spotted Shag, Nicobar Pigeon, Tawny Owl, Pacific Sea-Eagle, NZ Falcon,
Sandwich Tern, Pyrrhuloxia, Qupanuaq, Merlin.

PR-6.3 **Food and caching**: Black-and-White Warbler, Scarlet Tanager
([DECISION] P22: the others choose [inv] or [fruit], not offered), Western
Screech-Owl, Canada Jay (B:Canada Jay 20260604), Ivory Gull, King Eider,
Northern Saw-Whet Owl, Piping Plover, Rock Ptarmigan, Pine Grosbeak, Tufted
Puffin, Varied Thrush ([DECISION] P39: caches [inv]), Great Spotted Kiwi,
North Island Kōkako, Rifleman, Tomtit, Yellowhead, Common Crane, Common Tern,
Red-Footed Falcon, Common Wood Pigeon ([DECISION] P30: a reset when uniform,
then a pair is needed), Crested Tit ([DECISION] P7: a "[wild]" cache with no
type is [rodent]), Marsh Tit, Western House Martin, Tree Pipit, Blood
Pheasant ([nectar] counts when in play), Crimson-Bellied Tragopan, Great
Argus, Taiwan Blue-Magpie ([DECISION] P45: the first die may be cached, else
the second must be), Whiskered Treeswift, Purple Sunbird, Western Jackdaw,
European Greenfinch, Yellow-Billed Magpie.

PR-6.4 **Eggs**: American Cliff Swallow ([DECISION] P19: itself once), Cactus
Wren (a star nest discarded: any bird), Eastern Meadowlark, Mountain Quail
([DECISION] P29: the chosen face's dice leave the feeder; an empty feeder
refills), Greater Snow Goose ([DECISION] P36: moves in canonical order;
sources never receive), Dartford Warbler, Meadow Pipit, Eurasian Blackcap,
European Stonechat, Lesser Spotted Woodpecker, Blue Duck, Common Pheasant,
Eurasian Curlew, Iberian Magpie, Italian Sparrow, Eurasian Siskin
([DECISION] P33: the giver's 2 eggs may go on different birds), Chinese
Copper Pheasant.

PR-6.5 **Bonus cards**: Black Rosy Finch, Eastern Whip-Poor-Will, Lesser
Prairie-Chicken, Evening Grosbeak, Qupanuaq, Rufous Hummingbird ([DECISION]
P26: drafted face up, as Titicaca Grebe M18), Rusty Blackbird, Blackpoll
Warbler, Western Capercaillie, Black Robin, Magenta Petrel, NZ Fairy Tern, NZ
Rock Wren, Shore Plover, South Island Takahē, Mediterranean Shearwater, Bali
Starling, Bengal Florican, Giant Fish Owl, Steppe Eagle ([DECISION] P27: the
bonus discard pile is public, so the draw is too), Sulu Hornbill, Western
Yellow Wagtail, Eurasian Skylark.

PR-6.6 **Plays, copies, moves**: Brown Creeper, Black-Capped Chickadee,
Garden Warbler, South Island Saddleback, Dovekie ([DECISION] P9: the player
with the most game-end birds), Yellow-Eyed Penguin, Alpine Swift, Brown
Thrasher, Phainopepla, Greater Racket-Tailed Drongo, Marsh Warbler, Variable
Oystercatcher (offered, as American Oystercatcher), Daurian Jackdaw.

PR-6.7 **Pink**: Boat-Tailed Grackle, California Scrub-Jay, Laughing Gull,
Ovenbird, Sharp-Tailed Grouse, Eurasian Blue Tit, Eurasian Skylark, Song
Thrush, Tundra Swan, Long-Tailed Cuckoo (as Shiny Cowbird), Weka,
Black-Necked Grebe ([DECISION] P37: 3 food = the printed icons, a "/" cost
counts 1), Eurasian Wren, Merlin, Black-and-Yellow Broadbill, Indian Courser.

PR-6.8 **Offered WHEN PLAYED powers** (Q11, [DECISION] P46): powers whose use
affects other players may be declined: Manx Shearwater (deck tucks),
Pyrrhuloxia (feeder reset), Dartford Warbler and Meadow Pipit (everyone lays),
Lesser Prairie-Chicken, Western Capercaillie, Black Robin (bonus cards
shared, given, passed), Eurasian Siskin (offers to the others, deck tuck), as
well as the drafts (Rufous Hummingbird family) offered before.

## PR-8. Hidden information

PR-8.1 New hidden or partly known zones, all handled by `determinize` and
`view` and covered by the determinization and encoder tests: known deck-top
cards (known to whoever put them back), given bonus cards (known to the
giver), cards drawn for a keep/tuck/put-back choice (`drawn`, private), and
revealed cards (public). Knowledge ends when the card moves out of sight
([DECISION] P47, P14): a discarded card is no longer privately known (so a
reshuffled one is hidden from everyone), a card moved by a private choice is
known to the chooser (and receiver) only, a known top card pushed below the
six tracked ones is forgotten, and a giver stops knowing a bonus card once
it leaves the receiver's hand.
