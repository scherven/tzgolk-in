# Brass: Birmingham — rules contract

The rules the engine implements, cited to the Roxley rulebook (v2018.11, printed
page numbers) the same way as the *Brass: Birmingham Lessons* artifact. Each
rule names where it lives in the code and the test that pins it down.
Rulings on points the rulebook leaves open are in **Rulings** below. Those are
the places to look first if a game looks wrong.

## Turn structure

| Rule | Cite | Code / test |
|---|---|---|
| Two eras, Canal then Rail. Each is played in rounds until the deck and all hands are empty: 8 / 9 / 10 rounds at 4 / 3 / 2 players | p.6 Rounds | `EraCheck`; `tests/fuzz.rs` checks round counts |
| 2 actions per turn; only 1 each in the first Canal round | p.6 Player Turns | `begin_turn` |
| Every action discards a card (Build discards the card it uses). Wild cards go back to their draw areas | p.6 | `discard_card` |
| Refill the hand to 8 after your turn while the deck lasts | p.6 | `end_turn` |
| Money spent goes on your Character tile. End of round: least spent goes first, ties keep their order | p.6 End of Round 1 | `round_end`; `turn_order_by_spending_with_stable_ties` |
| Income: take your income level, or pay it if negative. No income after the final round of the game | p.6 End of Round 2 | `pay_income`; `no_income_after_the_last_rail_round` |
| Shortfall: remove your Industry tiles for half their cost (rounded down) until you can pay. With none left, lose 1 VP per £1 short | p.6 Take Income | `Shortfall`; `negative_income_shortfall_sells_tiles_then_costs_vp` |
| Income track: spaces 0–10 are levels −10..0, then 2 / 3 / 4 spaces per level, up to level 30 | p.8 | `income_level`; `income_track` |

## Setup (p.4–5)

- Cards showing more players than are playing are removed: decks of 40 / 54 / 64 cards
  (`deck_sizes_give_the_rulebook_round_counts`).
- Merchant tiles go on the spaces for this player count: 5 / 7 / 9 tiles. Each non-blank tile gets 1 beer.
- Coal Market 13 cubes (one £1 space empty); Iron Market 8 cubes (both £1 spaces empty).
- £17, income space 10, VP 0. Hand of 8 plus one face-down Discard Pile card. Turn order is random.

## Network, connection, resources

| Rule | Cite | Code / test |
|---|---|---|
| Your network: locations with your Industry tiles, or touching your Link tiles | p.8 | `network` |
| Connected: a route of Link tiles of any owner | p.8 | `bfs` |
| Coal: closest connected unflipped Coal Mine (fewest Links). Ties are your choice. If none, the Coal Market, which needs a connection to a merchant location. Empty market: £8 | p.8 Consuming Coal | `coal_candidates`, `coal_cost`; `coal_comes_from_the_closest_mines_with_a_choice_on_ties`, `market_coal_needs_a_merchant_connection`, `an_empty_coal_market_still_sells_at_8` |
| Iron: any unflipped Iron Works, free, no connection. If none, the Iron Market, no connection needed. Empty market: £6 | p.8 Consuming Iron | `iron_candidates`; `iron_comes_free_from_any_iron_works` |
| Beer: your own Brewery (anywhere), an opponent's connected Brewery, or the beer beside the merchant you sell to | p.8 Consuming Beer | `beer_candidates` |
| The last resource taken flips the tile, and its owner's income goes up, even on another player's turn | p.8 | `take_cube` → `flip` |

## Actions

**Build** (p.9–10)
- Location card: any industry at that town, network or not. Wild Location: any town (not a Farm Brewery).
- Industry card / Wild Industry: that industry, in your network. If you have no Industry or Link tiles on the board, anywhere.
- Farm Breweries: Brewery or Wild Industry card only.
- Use a space showing only that industry's icon if one is free (`build_uses_a_single_icon_space_first`).
- Canal Era: at most 1 of your tiles per location. Rail Era: no level I tiles, except Pottery I. Tiles marked "no canal" (Brewery IV, Pottery V) are Rail-only.
- Pay the cost on the mat plus coal and iron. Coal Mine / Iron Works get their cubes, and a Brewery gets 1 beer (Canal) or 2 (Rail).
- A new Coal Mine connected to any merchant location, and every new Iron Works, sends cubes to its market straight away. The most expensive empty space fills first, and you collect its price.
- Overbuild: a higher level of the same industry. Your own tile can be any industry. An opponent's tile only if it is a Coal Mine or Iron Works and that resource is gone from the whole board and its market. The old tile leaves the game.

**Network** (p.11): Canal £3. Each player has 14 Link tiles (p.1); with all 14 on the board, no more Links (`a_player_has_only_14_link_tiles`). Rail £5 plus 1 coal connected to the new Link. In the Rail Era you may add a second Link in the same action: £15 in all, plus its own coal and 1 beer from a Brewery (not merchant beer).

**Develop** (p.11): remove 1 or 2 lowest tiles from your mat, 1 iron each. Pottery tiles with a lightbulb (I, III) can't be developed.

**Sell** (p.10): flip an unflipped Cotton Mill / Manufacturer / Pottery that is connected to a merchant buying it, paying its beer. Repeat for more tiles. Merchant beer gives a bonus: Gloucester develop (no iron), Oxford +2 income spaces, Warrington £5, Nottingham 3 VP, Shrewsbury 4 VP.

**Loan** (p.11): £30, income back 3 levels to the top space of the new level. Not allowed below level −10.

**Scout** (p.11): discard 3 cards, take both Wild cards. Not allowed while holding a Wild card.

## End of era (p.7)

1. Each Link scores the link icons of the locations it touches: flipped Industry tiles' icons, and 2 for a merchant location. Links are then removed.
2. Flipped Industry tiles score their VPs.
3. (Canal only) Level I tiles leave the board, merchant beer is refilled, all cards are reshuffled and 8 are dealt to each player.

Winner: most VP; ties go to higher income, then more money (`winner_ties_break_on_income_then_money`).

## Rulings

These are calls the rulebook doesn't make explicitly. Each can be changed in one place.

1. **Link icons count only on flipped tiles.** The unflipped side shows the beer cost in that corner, not ⟷ (the Lessons artifact flags this gap). Merchant locations count 2 each, whether or not a merchant tile is there.
2. **Routes run through merchant locations.** They are ordinary locations in the connection graph.
3. **Any merchant location gives market access**, including Warrington/Nottingham when they have no tile at 2–3 players. The rulebook says "even without a Merchant tile".
4. **Merchant beer pays only for beer you need.** A 0-beer tile (Manufacturer III / VII) can't take a merchant barrel or its bonus. At most one merchant barrel per tile sold.
5. **The Gloucester develop bonus can be declined.**
6. **Coal distance for a rail Link** is measured from the nearer end of the new Link, with the new Link already in place, so a mine at either end is distance 0. *Still open: the rulebook doesn't say how to measure "closest" for a Link.*
7. **No Scouting with a Wild card in hand**, even one you would discard for the Scout.
8. **The face-down Canal discard is hidden from everyone**, its owner included (for `determinize`). It exists so the deck runs out exactly: the first Canal round has 1 action, so each player plays one fewer card that era.
9. **Selling picks a merchant location, not a tile.** Two tiles there that both buy the good are interchangeable. Only their beer could differ, and the engine offers that beer if either tile has it.
10. **Overbuilding is allowed even when an empty matching space exists.**
11. **A second rail Link is offered only if all of it is affordable at that moment**: the £10, the coal and the beer.
12. **Scouting can shorten an era.** Scout nets −1 card, so late scouting ends hands early. This falls out of the rules; it is not a change.
13. **A shortfall never removes a £0 tile** (Pottery II / IV, half of £0). Only tiles that raise money are offered; with none left, the rest is paid in VP and £0 tiles stay. Matches BrassZero's engine (found by the bridge, 2026-12-09); rules version 2.

## Data

- Tile stats and lines: TTS mod `ikegami/tts_brass` (`lib/App/Birmingham.ttslua`).
- Build spaces and card counts: `AndreSteenbergen/brass-birmingham` and `npow/brass-birmingham` (they agree).
- Merchant tiles: the TTS mod's three merchant decks. At 2p: cotton, goods, all, 2 blank. 3p adds blank and pottery; 4p adds cotton and goods. **Confirmed against a physical set (2026-12-09).** `npow/brass-birmingham` has a different 3p/4p mix and is wrong.
- Deck sizes check against the round counts; tile counts against the component list (`tests/rules.rs`).

**Checked against a physical set (2026-12-09)**:
- merchant tile mix
- card counts per player count
- the board: build spaces and their icons, farm breweries, canal / rail / both lines, markets, income track
- tile totals (45 per colour)

Rulings 3, 7, 8 and 10 were confirmed. The Manufacturer III / VII case under ruling 4 was also confirmed.

Not checked:
- the stats of individual mat tiles. These come from the TTS mod, and the review agent found that npow's data matches.
- ruling 6 (rail-link coal distance). The owner's rulebook doesn't settle it.
