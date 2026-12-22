# Magic Origins (ORI): card check (2026-12-21)

Why ORI: a stepping stone before DSK. It's a core-style set with a few simple mechanics: renown, spell mastery, prowess, menace, and five flip planeswalkers.

Source: phase's own coverage verdicts (`phase.nosync/data/coverage-data.json`). They come from our phase branch `tzgolk/base` at 996879e, Dec 16. The set has 252 draftable cards (no basics).

## Result

26 cards (27 card faces) have at least one rules clause phase marks as missing or misparsed. That is 89.7% coverage. 14 of them are commons or uncommons.

The list:
- Missing: the clause becomes a no-op.
- Misparse: phase parses the clause, but it does something different from the card text.

| Rarity | Card | What phase gets wrong |
|---|---|---|
| C | Chandra's Fury | Misparse (dropped qualifier): the 1 damage should hit only that player's creatures; it likely hits every creature |
| C | Dark Dabbling | Misparse (wrong count): the spell mastery "regenerate each other creature you control" clause |
| C | Enshrouding Mist | Missing: "If it's renowned, untap it" |
| C | Nissa's Pilgrimage | Missing: spell mastery "three Forests instead of two" |
| C | Send to Sleep | Misparse (wrong duration): spell mastery "don't untap during their controllers' next untap steps" |
| C | Suppression Bonds | Misparse (wrong target): "Enchant nonland permanent" |
| C | Touch of Moonglove | Missing: the trigger "whenever a creature dealt damage by that creature dies, its controller loses 2 life" |
| C | Vine Snare | Misparse (wrong target): "creatures with power 4 or less" |
| U | Goblin Glory Chaser | Missing: "as long as it's renowned, it has menace" |
| U | Joraga Invocation | Missing: "must be blocked this turn if able" |
| U | Necromantic Summons | Missing: spell mastery "+2 counters" |
| U | Prism Ring | Misparse (dropped qualifier): "spell of the chosen color" |
| U | Sentinel of the Eternal Watch | Misparse (wrong player): "tap target creature that player controls" |
| U | Swift Reckoning | Misparse: spell mastery "cast as though it had flash" |
| R | Alhammarret, High Arbiter | Missing: reveal hands and name a card |
| R | Gaea's Revenge | Misparse: "can't be the target of nongreen spells or abilities from nongreen sources" |
| R | Gilt-Leaf Winnower | Misparse (dropped qualifier): "non-Elf, power and toughness not equal" |
| R | Honored Hierarch | Missing: "as long as it's renowned" mana ability |
| R | Infinite Obliteration | Misparse: "choose a creature card name" |
| R | Kothophed, Soul Hoarder | Missing: the trigger "a permanent owned by another player is put into a graveyard" |
| R | Talent of the Telepath | Missing: spell mastery "cast up to two instead" |
| M | Chandra, Fire of Kaladesh // Chandra, Roaring Flame | Missing: the front's "has dealt 3 or more damage this turn" condition, so it may flip at once or never. The back's −7 is missing its emblem |
| M | Erebos's Titan | Missing: the trigger "a creature card leaves an opponent's graveyard" |
| M | Jace, Vryn's Prodigy // Jace, Telepath Unbound | Back face misparse: "exile it instead" on the −3 |
| M | Kytheon, Hero of Akros // Gideon, Battle-Forged | Back face missing: the +2 "attacks Gideon if able" |
| M | Nissa, Vastwood Seer // Nissa, Sage Animist | Back face misparse: the −7 "They're still lands" |

## Cards phase marks as supported, spot-checked

I read the parses of all 32 supported ORI cards that use renown, spell mastery or transform. They match the card text. That includes:
- Calculated Dismissal: it keeps "unless its controller pays {3}" (`unless_pay`);
- the transform conditions of Jace, Nissa, Liliana and Kytheon (front faces).

A clean parse doesn't prove the card plays correctly. The play check below is the test for that.

## Still to do

- **Play check:** `set_check.py` over 50 rooms of ORI with heuristic agents, plus FDN as a baseline. It reports games that got stuck, crashed or hit a limit, and moves the engine offered and then refused. It is queued on the shared CPU lane (`lab/queue/cpu/001-ori-set-check`). Results go to `mtg/data.nosync/ori-check/rooms/`.
- **Phase upstream:** phase main has 132 commits we haven't merged. `tools/sync-phase.sh` stopped on 18 conflicts and aborted the merge, so phase is unchanged. The 132 commits don't appear to fix any card above. A Scythe of the Wretched fix ("creatures dealt damage by the equipped creature") is related to Touch of Moonglove's trigger.
