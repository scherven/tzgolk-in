# Wingspan Americas — engine specification

This layers on top of `RULES-CORE.md` and composes with `RULES-EUROPEAN.md`,
`RULES-OCEANIA.md` and `RULES-ASIA.md`: every rule there still applies unless a
rule here changes it. It covers the 111 Americas birds, the 40 hummingbird
cards with the hummingbird garden, mat overlays and tracks, the 5 new goal
tiles, the 8 new bonus cards and the new round-end order, for a standard
(competitive, 2–5 player) game.

Markers, as in RULES-CORE.md:
- **[DECISION]**: an ambiguity resolved by the most rule-faithful reading;
  each one is logged in `DECISIONS-PENDING.md` (M1, M2, …) for the user's review.

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **AE**: `rulebooks/WS_AE_Rulebook_r12.pdf` (printed page numbers)
- **INS**: `rulebooks/WS_Amer_InsertPaper.pdf` (the corrected End of Round Reference)
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`
- **G<id>**: general ruling in `wingsearch/general.json`
- **HB**: `wingsearch/hummingbirds.json` (group, benefit, beak, bonus columns)

Precedence is the core one: printed card > card ruling > rulebook > general
ruling. The Americas birds carry no appendix notes in master.json; AE pp.9–10
("Bird Clarifications") take their place.

---

## AM-1. Components and setup

AM-1.1 **Game option.** `Config::sets` bit `Set::Americas` (`Config::
americas`). The 111 Americas birds (master.json `Set == americas`) join the
deck; the hummingbird module comes with them (AE p.2: "Set up as normal. You
can play with or without other expansions. In addition, do the following").
Without the bit the game is exactly the game of the other sets (fuzz totals
unchanged, §AM-7.2).

AM-1.2 **Left out** ([DECISION] M1): the Automa material (the Charm Champion
bonus card, Automa cards), the optional "shorter game" variant (AE p.7: one
action cube fewer; optional, not a rule) and the Asia Duet map interplay
(Duet mode is not implemented, RULES-ASIA §AS-1.2). The egg miniatures,
Nesting Box label and scorepad change nothing.

AM-1.3 **Setup** (AE p.2), after the core setup's feeder roll and before the
tray: shuffle the 40 hummingbird cards (HB) into a face-down deck (`GameState::
hum_deck`, no order, as the bird deck); place 1 face up on each of the 5
garden spaces; each player places a mat overlay, draws a random hummingbird
onto the hummingbird space of their grassland, and takes a random hummingbird
track side with 5 tokens on START. Chance frames: `DrawHum`, `PickTrack`.

AM-1.4 **Track sides.** A track has 5 columns (one per hummingbird group, in
the order bee, brilliant, emerald, mango, topaz), START (worth -3) and 8
spaces above it worth 0, 1, 2, 3, 4, 6, 8, 10 (AE p.5). Some spaces carry a
[hummingbird] icon. On every side printed in AE (pp.2, 4, 5) each column has
two icons, on the spaces worth 0 and 4, 1 and 6, 2 and 8, or 3 and 10 (the
last twice). **[DECISION] M3**: only the two sides printed in AE are known;
each player's side is drawn at random from them (`data::TRACK_SIDES`);
players may hold the same side.

AM-1.5 **Mat overlay** (AE p.2, p.4): the overlay covers the left section of
the mat and adds a hummingbird space to the forest, grassland and wetland
rows ("then activate brown powers, then [hummingbird]"). With Oceania it is
placed nectar side up: the spent-nectar spaces stay (RULES-OCEANIA §OC-2.4).
The mats themselves (core or Oceania) are unchanged.

AM-1.6 **Nectar** (AE p.7). Nectar is in play with Americas even without
Oceania (hummingbird benefits, bird costs): it is wild when paying a bird's
food cost (2-for-1 still applies), may pay "any food" (mat upgrades, powers
asking for any food), and never stands in for a named food in a power.
Without Oceania nothing happens to nectar at round end and spent nectar is
not placed on the mat (no nectar majority). **[DECISION] M24**: a "gain 1
[wild]" may give [nectar] whenever nectar is in play (as with Oceania, O3),
except where the card says "not nectar" (Little Tinamou, Red-Billed
Scythebill).

AM-1.7 **Bonus cards.** The 8 Americas bonus cards (bonus.json `Set ==
americas` without the Automa card) join the bonus deck (§AM-5).

AM-1.8 **Goals.** The 5 Americas goal tiles (goals.json `Set == americas`,
paired by `Reverse`) join the goal tiles (§AM-4).

AM-1.9 **Card data.** Seven birds mark their one-of cost with "X" in
master.json (Ferruginous Pygmy-Owl, Firewood-Gatherer, Grassland Sparrow, Inca
Tern, Red-Breasted Meadowlark, Red-Crested Cardinal, Rufous-Collared Sparrow).
**[DECISION] M2**: read as "/" (Total food cost == 1 in every case; the
printed cards are not available). Bonus keywords (AE p.11) come from the
master.json columns: Firewood-Gatherer is not a Photographer bird and Horned
Guan is an Anatomist bird (AE p.10), as the columns already say.

AM-1.10 **Power colours.** The 111 birds: 67 brown, 16 white, 11 pink, 12 teal,
5 yellow (wingsearch `Color`). Teal round-end powers work as in RULES-EUROPEAN
§EU-2.1 and yellow game-end powers as in RULES-OCEANIA §OC-4.2 (AE p.9),
whatever other sets are in play.

## AM-2. Hummingbirds and the garden

AM-2.1 **Hummingbird cards** (HB; AE p.3, p.6): 40 cards, 8 per group (bees &
mountaingems, brilliants & coquettes, emeralds, mangoes, topazes/jacobins/
hermits), each with a benefit: draw 1 card (tray or deck); gain 1 [nectar];
lay 1 egg on any of your birds; a benefit by the row it is attracted to
(forest: 1 food from the feeder; grassland: lay 1 egg; wetland: draw 1 card);
advance any 1 of your tokens. They are not bird cards (`data::HUMMINGBIRDS`,
own ids) and are always face up.

AM-2.2 **The hummingbird action** (AE p.4). After a row action (gain food, lay
eggs, draw cards; not play a bird) and its brown powers, the cube reaches the
row's hummingbird space: if it is empty, **attract** a hummingbird to it; if
it holds one, **return** it. **[DECISION] M4** (revised): the action is
taken whenever it is possible (AE p.4 "you will take a hummingbird action";
Q11's declines are for benefits, not actions); with nothing to attract it is
skipped. Benefits that give a die from the shared feeder may be declined
(Q11). Extra actions from [hummingbird] track spaces stay optional (a
benefit). It comes before the end-of-turn effects (G20260520b).

AM-2.3 **Attract** (AE p.4): take the top hummingbird of a garden space or
draw one from the deck (a chance event), place it on the empty space and
gain its benefit (benefits that only help you are applied, Q11). **No
bumping**: only onto an empty space (AE p.5).

AM-2.4 **Return** (AE p.4–5): place the hummingbird on any garden space,
usually covering the hummingbird there (a stack: only its top can be
attracted), then move up 1 space on the track, in the column of the returned
hummingbird or of the one it covered. The garden is refilled like the tray:
empty spaces at the end of every turn, discarded and refilled at round end;
the deck reshuffles its discards when it runs out (AE p.5).
**[DECISION] M8**: empty garden spaces are interchangeable, so only the first
is offered; when either column is finished, the choice is the free choice of
§AM-3.2 (the same outcomes).

AM-2.5 **No takebacks** (AE p.5): you may never attract a hummingbird you
returned earlier this turn (attracting then returning is fine).
`Player::hum_returned`, cleared at every turn start and at round end (the
round-end powers of one round count as one period).

AM-2.6 **Hummingbird spaces hold only hummingbirds** (AE p.6): no bird is
played on them, no card tucked, no food cached, no egg laid.

AM-2.7 **Hummingbirds are birds** (AE p.6) for anything that counts birds: a
hummingbird on your mat is in your preserve and in that habitat; an empty
hummingbird space is an empty space in that habitat. Their traits: smaller
than any wingspan criterion and any other bird; 0 points; all habitats; no
food cost; egg limit 0; white with no power; their names count for bonus
cards (HB columns). Attracting is not playing and returning is not
discarding (AE p.6). So, with Americas ([DECISION] M5):
- birds in a habitat / on the mat: goals (§AM-4.2), Ecologist, "player(s)
  with the fewest birds in [habitat]" (core), Plains-Wanderer family,
  Brazilian Merganser family, Desert Finch, Stork-Billed Kingfisher, Least
  Seedsnipe;
- empty spaces: Great Crested Grebe family (§EU-3.5), Rufous-Naped Wren,
  Southern Lapwing;
- **[DECISION] M12**: a hummingbird is left of every bird of its row
  (Fire-Fronted Serin counts it);
- nests, eggs, tucks and caches: none (no adjacency or column power can use
  a hummingbird: it has no nest and takes nothing).

## AM-3. The hummingbird track

AM-3.1 **Moving up** (AE p.5): one space per return (§AM-2.4) or "advance"
benefit.

AM-3.2 **Off the end**: a token that would go past its last space stays, and
another token of your choice moves instead (`HFrame::Advance`).

AM-3.3 **[hummingbird] spaces**: a token landing on one gives another
hummingbird action (attract or return) in any habitat (optional, §AM-2.2).
Moving down never triggers one (B:Crested Oropendola 20260713).

AM-3.4 **Scoring** (AE p.5): at game end, the sum of the point values of
your 5 tokens (START -3). **[DECISION] M36**: a total score below 0 (only
possible very early) counts as 0.

## AM-4. End of round and goals

AM-4.1 **Round end** (INS, replacing AE's reference tile): 1. round-end (teal)
powers; 2. discard unused nectar (only with Oceania); 3. score the goal; 4.
remove the cubes; 5. discard and refill the tray and the garden; 6. after
round 4, game-end (yellow) powers, else pass the first-player token. The
game-end step of RULES-OCEANIA §OC-4.2 runs whenever Americas is in play
(yellow birds).

AM-4.2 **Counting hummingbirds** ([DECISION] M6): Birds in [habitat] / total
birds / birds in one row: +1 per hummingbird; birds with no eggs: hummingbirds
count; birds worth ≤ 3, white or no power, beak left / right (HB beak):
hummingbirds count; filled columns: the 3 hummingbird spaces are a column
of the mat and count when all hold a hummingbird.

AM-4.3 **New goals** (AE p.8):

| goal | green (majority) | blue (max 5) |
|---|---|---|
| Birds worth even points (0, 2, 4, 6, 8) | count; hummingbirds count (0) | count |
| Birds worth odd points | count | count |
| Different point values on birds | distinct printed points; a hummingbird may count as 0 | count |
| Total of egg limits | sum of printed egg limits | sum / 5, rounded down |
| Hummingbird points | total value of your tokens | value of your best token |
| [bee] / [brilliant] / [emerald] / [mango] / [topaz] | spaces that token advanced | that token's point value |

AM-4.4 **Eligibility**: a player who moved a token at least once is eligible
for the [group] goals even with 0 or negative points (AE p.8). **[DECISION]
M7**: the same for Hummingbird Points (any token moved); the other goals need
at least 1 of the item (RULES-CORE §9.2). A negative value ranks below 0. Blue
values are clamped to 0..5.

## AM-5. Bonus cards (bonus.json; AE p.1)

| card | counts | points |
|---|---|---|
| Apiarist / Brilliant / Emerald / Mango / Topaz Specialist | point value of that group's token | 3–4: 3; 6–8: 4; 10: 6 |
| Ecolodge Owner | highest minus lowest token value | 0–2: 6; 3: 3; 4+: 0 |
| Hummingbird Counter | [hummingbird] spaces reached or passed (B:Hummingbird Counter 20260812); "reached or exceeded": a token moved back down keeps what it reached (`Player::track_max`) | 1 each |
| Hummingbird Gardener | tokens worth at least 4 points | 2 each |

AM-5.1 Existing bonus cards count hummingbirds on the mat through their HB
columns (Anatomist, Cartographer, Photographer, Backyard Birder, Bird Bander,
Passerine Specialist, Small Clutch Specialist), Ecologist through §AM-2.7,
Ethologist as a white bird in its row, the Data Analysts as the first bird
of its row with the smallest wingspan, the Rangers as the first bird of its
row worth 0 ([DECISION] M6).

## AM-6. Power families

Encodings are in `src/data/powers.rs` (`americas_power`), run-time code in
`src/power_americas.rs` and `src/hum.rs`. All RULES-CORE §5 rules apply.

AM-6.1 **Hummingbirds.** Card abilities that attract or return are not
limited to the bird's habitat (B:Blue-and-Yellow Macaw 20260209a, B:Orange-
Breasted Bunting 20260109); an attracted hummingbird gives its benefit
(B:Altamira Oriole 20260208a); a return moves up the track as usual.
- Altamira Oriole: attract 1 to another row. Blue-Grey Tanager: attract 1.
- Blue-and-Yellow Macaw: tuck 1 from hand to attract 1. Scarlet Macaw: tuck
  1 from hand to return 1. Strange-Tailed Tyrant: tuck 1 from hand to return
  the hummingbird of this row.
- Bananaquit ([forest]), Clay-Colored Thrush ([wetland]): return it if there.
- Golden-Headed Manakin ([emerald]/[mango]), Orange-Breasted Bunting
  ([mango]/[topaz]), Resplendent Quetzal ([brilliant]/[emerald]), Tropical
  Parula ([bee]/[topaz]), Vermilion Flycatcher ([bee]/[brilliant]): attract
  or return 1 of those groups. **[DECISION] M9**: attracted from the garden
  tops only (a deck draw cannot be chosen by group).
- Common Pauraque (white; all may attract 1), Screaming Piha (all may take a
  hummingbird action), Turquoise-Browed Motmot (all may return 1): starting
  with the player of the owner's choice, then clockwise; each may decline.
  **[DECISION] M28**: the white Pauraque is offered yes/no (Q11, as A23).
- Verdin: discard 1 [invertebrate] to take 1 hummingbird action.
- Crested Oropendola: move 1 token down 1 space (not below START) to tuck 2
  from the deck.
- Bat Falcon (predator): look at 2 hummingbirds from their deck; if either
  is of a group you have on your mat, tuck 1 behind it (a tucked card,
  B:Bat Falcon 20260213a; a predator success); discard the rest. **[DECISION]
  M10**: the looked-at cards are revealed (Q8); the tuck is automatic (Q5),
  the lowest id when both qualify.
- Muscovy Duck (teal): attract up to 2 (B:Muscovy Duck 20260213: only into
  open spaces; nectar gained as normal). Andean Cock-of-the-Rock (teal):
  return up to 2. **[DECISION] M40**: choosing the power is its "yes"; the
  second action may be declined.
- Antioquia Brushfinch (white): 1 bonus card per hummingbird on your mat; keep 1.

AM-6.2 **Bonus cards.** Black Rail ([ground]), Horned Guan ([platform]),
Marsh Seedeater ([bowl]), Sun Parakeet ([cavity]) (white): draw 1 per bird
with that nest (star nests count); keep 1. Brazilian Merganser ([wetland]),
White-Browed Tit-Spinetail ([forest]) (white): 1 per bird in that habitat
(hummingbirds count); keep 1. Titicaca Grebe (white): draw players + 1; each
player from you keeps 1 and you keep the last (B:Titicaca Grebe 20260226:
each looks at the remaining cards). **[DECISION] M18**: offered yes/no
(Q11); the drawn cards are revealed to everyone and the kept ones are public.

AM-6.3 **Cards and tucking.**
- Amazonian Parrotlet (teal): draw 2 from the deck; tuck either or both.
- American Flamingo: tuck up to 2 from hand; if at least 1, 1 [invertebrate].
- Hooded Siskin: draw 1 from the deck; [seed] in its cost: tuck it; else
  discard it and gain 1 [seed]. Blue-Headed Parrot: draw 1; [seed] or [fruit]
  in its cost: discard it and gain 1 of those (choose when both, B:Blue-Headed
  Parrot 20260305; AE p.9); else tuck it. **[DECISION] M30**: the card is
  revealed to prove its cost.
- Brazilian Teal (right) / Chiloé Wigeon (left): if that neighbour has at
  least 2 cards in hand, draw 1.
- Great-Tailed Grackle: tuck 1 from the deck, or up to 3 from hand.
- Inca Tern: discard up to 3 from hand to draw that many (tray or deck).
  **[DECISION] M35**: no more than the cards that can be drawn.
- Scarlet Ibis: you may reset the tray first; tuck 1 from hand to draw 1.
  **[DECISION] M31**: the reset is offered only while a card can refill it.
- Snowy Albatross: take the tray card with the largest wingspan (a star
  wingspan may be the largest, AE p.10; ties: choose).
- Southern Rough-Winged Swallow ([invertebrate]), Western Rockhopper Penguin
  ([fish]): discard 1 to draw 2 (tray or deck); tuck either or both.
- Southern Screamer: **[DECISION] M16**: tuck 1 from hand, or discard 1
  tucked card from behind it to draw 3. The discarded tucked card leaves
  play (the engine does not track which card is behind which bird, as O21).
- Sungrebe: discard 1 egg to draw 1; you may discard 1 more to draw 2 more.
- Sunbittern (teal): every player, from you, draws 4 from the deck and keeps
  1; you may tuck 1 of the rest instead of discarding it. **[DECISION] M22**:
  keeping is mandatory, tucking optional.
- Wattled Jacana: refill the tray (only empty slots, B:Wattled Jacana
  20260520); if you do, you may trade 1 hand card for 1 tray card.
  **[DECISION] M32**: take the tray card first, then give a hand card (not the
  one taken), face up into its slot.
- White-Throated Magpie-Jay (teal): tuck 1 hand card behind each of any
  adjacent birds (no diagonals); draw 1 from the deck per tuck.
- Yellow Warbler (white): every other player, from your left, draws 2 from
  the deck, keeps 1 and gives you 1; you draw 2 more and keep 2 of these
  cards, discarding the rest. **[DECISION] M21**: offered yes/no (Q11); a
  given card is known to giver and receiver (`GameState::gift`); with fewer
  cards drawn, as far as possible.

AM-6.4 **Food and caching.** Birds "from the birdfeeder" take the dice;
cached food is not gained (§EU-3.3).
- Amazon Kingfisher ([fish]), Boat-Billed Heron (teal; [invertebrate],
  [fish]), Roadside Hawk (teal; [invertebrate], [rodent]): reset the feeder,
  cache every die showing those foods (a dual die counts, as RULES-CORE §5.18).
- Cocoi Heron, Jabiru, Little Blue Heron, Rufescent Tiger-Heron, Spectacled
  Owl: reset the feeder, cache 1 die of the named foods if available.
- Savanna Hawk: the same with [invertebrate]/[rodent]; if you do, all players
  gain 1 of that food.
- Harpy Eagle (predator): cache 1 [rodent] from the supply (a success).
- Red-Legged Seriema: discard 1 [seed] to reset; then gain every [seed] die
  and cache every [rodent] die of that one roll (B:Red-Legged Seriema 20260731).
- Great Potoo: you may reset first; gain 1 [invertebrate] die if available.
- Spotted Puffbird: 1 [invertebrate] from the supply. Squirrel Cuckoo: cache
  1 food from your supply here.
- Great Curassow: gain 1 [wild]; every player with fewer of it than you (after
  your gain) gains 1. Oilbird: choose a food; every player without it, you
  included, gains 1. Red-Billed Scythebill: 1 food (not [nectar]) of a type
  no die shows. Red-Headed Barbet: 1 food of a type in another player's supply.
- Tropical Royal Flycatcher: give 1 [invertebrate] from your supply to
  another player; gain 2. **[DECISION] M39**: the recipient gains it.
- Little Tinamou: all players may discard 1 egg from a [forest] bird for 1
  food, not [nectar].
- Limpkin (predator): discard 1 card with [invertebrate] in its cost from the
  tray or your hand; if you do, cache 1 [invertebrate] (a success).
- Ferruginous Pygmy-Owl (predator): tuck 1 hand bird with wingspan < 75 cm
  (star counts); if you do, cache 1 [invertebrate] or [rodent]. **[DECISION]
  M17/M14**: the card is shown; [rodent] is cached (only Pellet Dissector
  reads the type, and it counts [rodent]).
- Keel-Billed Toucan ([fruit]), White-Tipped Dove ([seed]) (teal): cache 1
  from the supply on each of up to 3 birds with it in their cost. **[DECISION]
  M13**: the birds are chosen automatically (cached food is 1 point anywhere;
  birds that may move away last, as A10).
- Rufous-Naped Wren (teal): per empty space in your [forest], 1
  [invertebrate]; cache any here (G20260503).

AM-6.5 **Eggs.**
- American Golden-Plover: 1 egg on a bird with no egg. Red-Breasted
  Meadowlark: discard 1 card to lay 1 egg on any bird. Elegant Trogon: discard
  1 [invertebrate] for 1 egg here. Grassland Sparrow: discard any number of
  [seed] for as many eggs here. Rufous-Collared Sparrow: discard 1 cached food
  from any of your birds to lay 2 eggs here.
- Variable Seedeater: discard 1 [seed]: 1 egg on each bird directly left and
  right; you may discard 1 more for 1 egg here.
- Firewood-Gatherer: move up to 3 eggs from your other birds here, or from
  here to your other birds (moved, not laid). **[DECISION] M20**: sources /
  destinations in slot order.
- Greater Rhea ([ground]), Orinoco Goose ([cavity]), Peruvian Sierra-Finch
  ([bowl]), Smooth-Billed Ani ([platform]): 1 egg here if at least 1 adjacent
  bird has that nest, 2 if at least 3 (star nests count, B:Orinoco Goose
  20260712; orthogonal only, AE p.9).
- Monk Parakeet (white): 1 egg on each star-nest bird.
- Least Seedsnipe (teal): 1 egg here per bird in your [wetland].
- Southern Lapwing (teal): per empty space in your [forest], 1 egg here or 1
  card from the deck, mixed freely (B:Southern Lapwing 20260214); the player
  may stop early (G20200404, [DECISION] M20 revised).
- Game end (yellow): King Vulture ([rodent] in cost), Long-Wattled
  Umbrellabird ([bowl] nest), Ocellated Turkey (no brown power), Spotted
  Nothura (egg limit ≥ 5), Vampire Ground-Finch ([wild] in cost): 1 egg on
  each such bird of yours.

AM-6.6 **Moving with the cube** (Great Kiskadee, Lineated Woodpecker, Tropical
Kingbird): if it is the rightmost bird of its habitat, it moves with the
action cube to another habitat and the turn continues there: only the brown
powers of the new habitat, left of the bird, activate; the old row's rest and
the new row's action do not (B:Great Kiskadee 20260208, B:Lineated Woodpecker
20260307). The cube now records the new row's action (B:Lineated Woodpecker
20260510); pinks keyed to the action use the original one (B:Great Kiskadee
20260208b). Repeated or copied, it does nothing (B:Great Kiskadee 20260713b):
it is never offered as a repeat, copy or Toco Toucan target. **[DECISION]
M19**: the row's hummingbird action is taken on the new habitat's space.

AM-6.7 **Copies.** Blue-Black Grassquit: copy the brown power of a bird in
another player's [grassland]. Nanday Parakeet: tuck 1 from hand; if you do,
copy a brown power on the mat of the player to your right. **[DECISION] M26**:
the copy-loop guard of O17 applies; both are copy powers for repeaters (Q6).
Toco Toucan (white): activate any or all brown powers of this row, in any
order, each once ([DECISION] M27).

AM-6.8 **Rufous Hornero** (white; AE p.9; B:Rufous Hornero 20260313, 20260211):
a placeholder egg on the first empty space of each habitat. A bird played
there counts it toward its egg cost; it is then discarded (also when the
cost is 0). Placeholders are not eggs and their spaces stay empty for
powers. A bird moving onto one moves it to the next empty space (AE p.9).
**[DECISION] M15**: one stack per habitat (a second Hornero adds to it, at the
current first empty space); with no empty space left it is discarded; a
sideways bird covering it moves it on.

AM-6.9 **"Play another bird in this column"** (Correndera Pipit, Red-Crested
Cardinal, Ultramarine Grosbeak; AE p.10): into another habitat whose leftmost
exposed space is this bird's column, paying the normal cost (`PlaySrc::
Column`). **[DECISION] M41**: not on top of or in place of a bird (Common
Buzzard / Southern Cassowary alternatives need no empty space).

AM-6.10 **Pink powers.**
- Resets (AE p.9–10): "another player resets the birdfeeder" — any reroll of
  all its dice, by a power, by choice when taking food, or when it empties —
  Ruddy Ground Dove (1 egg here); Barred Antshrike ([invertebrate]), Paradise
  Tanager ([fruit]), Plain Chachalaca ([seed]) (gain 1 from the supply if the
  feeder shows it right after the roll); Yellow-Headed Caracara (predator:
  cache 1 [invertebrate] or [rodent] shown). They look at the dice right
  after the roll, take none, cache at most 1, and cannot force a reroll.
  **[DECISION] M11**: the resetter is the player whose decision caused the
  reroll (`GameState::actor`); a dual face shows both foods; resets during
  round-end powers trigger nothing (§EU-2.1); the windows open when the
  resetting power or action finishes, like the tuck windows. The Caracara is
  offered and caches [rodent] when it shows ([DECISION] M14); its success
  opens no other pink (no pink power triggers another).
- Andean Condor: another player tucks a card on their turn: draw 1 from the
  deck at the end of that turn.
- Blue-Footed Booby (lay eggs action): tuck 1 from hand here. Neotropic
  Cormorant (lay eggs action): all players gain 1 [fish], you 1 more
  ([DECISION] M29: offered; the active player gains too). Shiny Cowbird (lay
  eggs action): 1 egg on another bird in this row.
- Magnificent Frigatebird (draw cards action): you both draw 1 from the deck.
- Hoatzin: another player plays a bird with no brown power: draw 1 at the end
  of their turn.

## AM-7. Engine notes

AM-7.1 **State.** `GameState::hum_deck` / `hum_discard` / `hum_limbo` /
`hum_tucked` / `garden` / `hum_h` (stacks), `pending_reset` / `reset_foods` /
`actor` (reset windows), `gift` / `gift_owner` (Yellow Warbler);
`Player::hum` / `track` / `track_side` / `hum_returned` / `hornero`. Steps
`Step::Garden(k)` and `Step::Group(g)` (10 more policy ids). Hummingbird
frames: `Frame::Hum(HFrame)`, chance frames `DrawHum`, `PickTrack`, outcome
`Outcome::Hum`. No hidden hummingbird zone: every hummingbird is face up, and
the deck's contents are known by elimination. The one new hidden zone is
`gift` (known to the owner and to each giver).

AM-7.2 **Unchanged games.** Without the Americas bit the engine takes exactly
the same decisions, chance events and results as before (fuzz totals for
every earlier set combination are identical).
