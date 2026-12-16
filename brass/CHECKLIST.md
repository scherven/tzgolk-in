# Checking the engine against your physical set

Tick each box, or write down what your copy shows instead. The tables in the
appendix are printed straight from the engine (`cargo run --release --bin datasheet`),
so they show exactly what the engine uses.

First, note which **edition / printing** you have (the rulebook's version date is on its back page):
- [ ] Edition, printing and rulebook version: ____________

## 1. Merchant tiles: the open question, most important

Each merchant tile has player-count marks along its top edge. Sort all of them
into piles by the smallest player count they're used at, and write down what's
in each pile:

- [ ] 2p tiles: ____ (engine: 2 blank, cotton, goods, all)
- [ ] 3p+ tiles: ____ (engine: blank, pottery · npow: pottery, goods)
- [ ] 4p tiles: ____ (engine: cotton, goods · npow: all, cotton)
- [ ] Merchant spaces on the board: Shrewsbury 1 (2p+), Gloucester 2 (2p+), Oxford 2 (2p+), Warrington 2 (3p+), Nottingham 2 (4p+)
- [ ] Beer bonuses: Shrewsbury 4 VP, Gloucester free develop, Oxford +2 income, Warrington £5, Nottingham 3 VP
- [ ] Each merchant location shows **2** link icons

## 2. Draw deck

The cards carry player-count marks too. Check the **Draw deck** table in the appendix.
- [ ] Location card counts per town
- [ ] Industry card counts, especially **Cotton/Manufacturer: 0 / 6 / 8** and Coal and Pottery: 2 / 2 / 3. These were the least certain.
- [ ] Totals 40 / 54 / 64
- [ ] Wild cards: 4 Wild Location + 4 Wild Industry, kept apart from the deck

## 3. Player mat

Check every column of the **Player mat** table in the appendix against a mat and its tiles. The most error-prone columns:
- [ ] **Link icons** on the *flipped* side (the engine counts none on unflipped tiles; check that unflipped tiles really have none)
- [ ] Income spaces gained on flipping (the engine counts *spaces* on the track, not levels)
- [ ] Lightbulb tiles: engine says only Pottery I and III
- [ ] "Canal" / "Rail" restrictions: engine says Pottery V and Brewery IV are rail-only, and every level I tile except Pottery I is canal-only
- [ ] Cubes placed: Coal 2/3/4/5, Iron 4/4/5/6; Brewery 1 beer in Canal, 2 in Rail
- [ ] 14 Link tiles per player

## 4. Board

- [ ] **Build spaces**: for each town, the number of spaces and the icons on each (appendix, "Build spaces per town")
- [ ] The two Farm Breweries: one by Cannock, and one on the Kidderminster–Worcester line
- [ ] **Lines**: which are canal+rail, canal-only and rail-only (appendix, "Lines"). The engine has only one canal-only line (Burton–Walsall), and 8 rail-only lines.
- [ ] Any line missing or extra (the engine has 39)
- [ ] Coal market: 14 cube spaces, £1…£7 then £8 when empty. Starts with 13 cubes.
- [ ] Iron market: 10 cube spaces, £1…£5 then £6 when empty. Starts with 8 cubes.
- [ ] Income track: spaces 0–10 are levels −10..0, then 2 / 3 / 4 spaces per level. Players start at space 10 (level 0) with £17.

## 5. Rulings to check in your rulebook / FAQ

These are calls I made where my sources were unclear (RULES.md → Rulings). Write down if your rulebook says otherwise:
- [ ] Merchant locations with no tile (e.g. Warrington at 2p) still give coal-market access and still score 2 link VP
- [ ] Coal for a rail link is measured from the nearer end of the new link
- [ ] You can't Scout while holding a Wild card
- [ ] You may overbuild even when an empty matching space exists
- [ ] Merchant beer is used only when the tile needs beer (Manufacturer III/VII need none, so they get no bonus)
- [ ] The face-down discard dealt at setup is hidden even from its owner

## Appendix: engine data

## Player mat (one row per physical tile, lowest first)

| Industry | Lvl | £ | Coal | Iron | Beer to sell | VP | Income spaces | Link icons | Canal | Rail | Lightbulb (no develop) | Cubes/beer |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Cotton Mill ×3 | 1 | 12 | 0 | 0 | 1 | 5 | 5 | 1 | yes | – | – | 0 |
| Cotton Mill ×2 | 2 | 14 | 1 | 0 | 1 | 5 | 4 | 2 | yes | yes | – | 0 |
| Cotton Mill ×3 | 3 | 16 | 1 | 1 | 1 | 9 | 3 | 1 | yes | yes | – | 0 |
| Cotton Mill ×3 | 4 | 18 | 1 | 1 | 1 | 12 | 2 | 1 | yes | yes | – | 0 |
| Coal Mine ×1 | 1 | 5 | 0 | 0 | 0 | 1 | 4 | 2 | yes | – | – | 2 |
| Coal Mine ×2 | 2 | 7 | 0 | 0 | 0 | 2 | 7 | 1 | yes | yes | – | 3 |
| Coal Mine ×2 | 3 | 8 | 0 | 1 | 0 | 3 | 6 | 1 | yes | yes | – | 4 |
| Coal Mine ×2 | 4 | 10 | 0 | 1 | 0 | 4 | 5 | 1 | yes | yes | – | 5 |
| Iron Works ×1 | 1 | 5 | 1 | 0 | 0 | 3 | 3 | 1 | yes | – | – | 4 |
| Iron Works ×1 | 2 | 7 | 1 | 0 | 0 | 5 | 3 | 1 | yes | yes | – | 4 |
| Iron Works ×1 | 3 | 9 | 1 | 0 | 0 | 7 | 2 | 1 | yes | yes | – | 5 |
| Iron Works ×1 | 4 | 12 | 1 | 0 | 0 | 9 | 1 | 1 | yes | yes | – | 6 |
| Manufacturer ×1 | 1 | 8 | 1 | 0 | 1 | 3 | 5 | 2 | yes | – | – | 0 |
| Manufacturer ×2 | 2 | 10 | 0 | 1 | 1 | 5 | 1 | 1 | yes | yes | – | 0 |
| Manufacturer ×1 | 3 | 12 | 2 | 0 | 0 | 4 | 4 | 0 | yes | yes | – | 0 |
| Manufacturer ×1 | 4 | 8 | 0 | 1 | 1 | 3 | 6 | 1 | yes | yes | – | 0 |
| Manufacturer ×2 | 5 | 16 | 1 | 0 | 2 | 8 | 2 | 2 | yes | yes | – | 0 |
| Manufacturer ×1 | 6 | 20 | 0 | 0 | 1 | 7 | 6 | 1 | yes | yes | – | 0 |
| Manufacturer ×1 | 7 | 16 | 1 | 1 | 0 | 9 | 4 | 0 | yes | yes | – | 0 |
| Manufacturer ×2 | 8 | 20 | 0 | 2 | 1 | 11 | 1 | 1 | yes | yes | – | 0 |
| Pottery ×1 | 1 | 17 | 0 | 1 | 1 | 10 | 5 | 1 | yes | yes | yes | 0 |
| Pottery ×1 | 2 | 0 | 1 | 0 | 1 | 1 | 1 | 1 | yes | yes | – | 0 |
| Pottery ×1 | 3 | 22 | 2 | 0 | 2 | 11 | 5 | 1 | yes | yes | yes | 0 |
| Pottery ×1 | 4 | 0 | 1 | 0 | 1 | 1 | 1 | 1 | yes | yes | – | 0 |
| Pottery ×1 | 5 | 24 | 2 | 0 | 2 | 20 | 5 | 1 | – | yes | – | 0 |
| Brewery ×2 | 1 | 5 | 0 | 1 | 0 | 4 | 4 | 2 | yes | – | – | 1 canal / 2 rail |
| Brewery ×2 | 2 | 7 | 0 | 1 | 0 | 5 | 5 | 2 | yes | yes | – | 1 canal / 2 rail |
| Brewery ×2 | 3 | 9 | 0 | 1 | 0 | 7 | 5 | 2 | yes | yes | – | 1 canal / 2 rail |
| Brewery ×1 | 4 | 9 | 0 | 1 | 0 | 10 | 5 | 2 | – | yes | – | 1 canal / 2 rail |

## Build spaces per town (each line is one space; icons on that space)

- Belper: cotton/manu · coal · pottery
- Derby: cotton/brewery · cotton/manu · iron
- Leek: cotton/manu · cotton/coal
- Stoke-on-Trent: cotton/manu · iron/pottery · manu
- Stone: cotton/brewery · coal/manu
- Uttoxeter: manu/brewery · cotton/brewery
- Stafford: manu/brewery · pottery
- Burton-on-Trent: coal/manu · brewery
- Cannock: coal/manu · coal
- Tamworth: cotton/coal · cotton/coal
- Walsall: iron/manu · manu/brewery
- Wolverhampton: manu · coal/manu
- Coalbrookdale: iron/brewery · iron · coal
- Dudley: coal · iron
- Kidderminster: cotton/coal · cotton
- Worcester: cotton · cotton
- Birmingham: cotton/manu · manu · iron · manu
- Coventry: pottery · coal/manu · iron/manu
- Nuneaton: manu/brewery · cotton/coal
- Redditch: coal/manu · iron
- Farm Brewery (Cannock): brewery
- Farm Brewery (Kidderminster): brewery

## Lines

**Canal and rail**
- Belper – Derby
- Birmingham – Coventry
- Birmingham – Dudley
- Birmingham – Oxford
- Birmingham – Tamworth
- Birmingham – Walsall
- Birmingham – Worcester
- Burton-on-Trent – Derby
- Burton-on-Trent – Stone
- Burton-on-Trent – Tamworth
- Cannock – Stafford
- Cannock – Farm Brewery (Cannock)
- Cannock – Walsall
- Cannock – Wolverhampton
- Coalbrookdale – Kidderminster
- Coalbrookdale – Shrewsbury
- Coalbrookdale – Wolverhampton
- Derby – Nottingham
- Dudley – Kidderminster
- Dudley – Wolverhampton
- Gloucester – Redditch
- Gloucester – Worcester
- Kidderminster – Farm Brewery (Kidderminster) – Worcester
- Leek – Stoke-on-Trent
- Nuneaton – Tamworth
- Redditch – Oxford
- Stafford – Stone
- Stoke-on-Trent – Stone
- Stoke-on-Trent – Warrington
- Walsall – Wolverhampton

**Canal only**
- Burton-on-Trent – Walsall

**Rail only**
- Belper – Leek
- Birmingham – Nuneaton
- Birmingham – Redditch
- Burton-on-Trent – Cannock
- Coventry – Nuneaton
- Derby – Uttoxeter
- Stone – Uttoxeter
- Tamworth – Walsall

## Merchant spaces

- Shrewsbury (in play at 2+ players)
- Gloucester (in play at 2+ players)
- Gloucester (in play at 2+ players)
- Oxford (in play at 2+ players)
- Oxford (in play at 2+ players)
- Warrington (in play at 3+ players)
- Warrington (in play at 3+ players)
- Nottingham (in play at 4+ players)
- Nottingham (in play at 4+ players)

## Merchant tiles by player count

- 2p: 2× blank, 1× buys cotton, 1× buys goods, 1× buys all
- 3p: 3× blank, 1× buys cotton, 1× buys goods, 1× buys pottery, 1× buys all
- 4p: 3× blank, 2× buys cotton, 2× buys goods, 1× buys pottery, 1× buys all

## Draw deck by player count

| Card | 2p | 3p | 4p |
|---|---|---|---|
| Belper | 0 | 0 | 2 |
| Derby | 0 | 0 | 3 |
| Leek | 0 | 2 | 2 |
| Stoke-on-Trent | 0 | 3 | 3 |
| Stone | 0 | 2 | 2 |
| Uttoxeter | 0 | 1 | 2 |
| Stafford | 2 | 2 | 2 |
| Burton-on-Trent | 2 | 2 | 2 |
| Cannock | 2 | 2 | 2 |
| Tamworth | 1 | 1 | 1 |
| Walsall | 1 | 1 | 1 |
| Wolverhampton | 2 | 2 | 2 |
| Coalbrookdale | 3 | 3 | 3 |
| Dudley | 2 | 2 | 2 |
| Kidderminster | 2 | 2 | 2 |
| Worcester | 2 | 2 | 2 |
| Birmingham | 3 | 3 | 3 |
| Coventry | 3 | 3 | 3 |
| Nuneaton | 1 | 1 | 1 |
| Redditch | 1 | 1 | 1 |
| Iron Works card | 4 | 4 | 4 |
| Coal Mine card | 2 | 2 | 3 |
| Pottery card | 2 | 2 | 3 |
| Brewery card | 5 | 5 | 5 |
| Cotton/Manufacturer card | 0 | 6 | 8 |

2p total: 40

3p total: 54

4p total: 64
