# Wingspan core rules — engine specification

This is the contract the Rust engine implements for the **core game**: 170 birds
plus the 10 Swift-Start birds (180 in all), 26 bonus cards, and 8 double-sided
goal tiles. Each expansion gets its own document that layers on top of this one.

Every rule cites a source. Markers:
- **[DECISION]**: the engine picks a representation the rules leave open.
- **[OPEN Qn]**: waiting on the user. Nothing [OPEN] gets implemented until it is answered.

Rev 2: incorporates two independent reviews (source fidelity, and adversarial
edge cases across all 180 power texts). Every ruling they cited was re-checked
against the data.

Sources (`wingspan/reference/`, gitignored, not redistributable):
- **RB**: `rulebooks/WS_Rulebook_r24.pdf` (core rulebook rev 24, printed page numbers)
- **APX**: `rulebooks/WS_Appendix_r17.pdf` (core appendix rev 17)
- **SS**: `rulebooks/WS_SwiftStartPlayerGuides_r9.pdf`
- **BU**: `rulebooks/Wingspan_BonusCards - Update Pack Cards.pdf` (2019 bonus-card update)
- **G<id>**: general ruling in `wingsearch/general.json`. Each has a source URL: Stonemaier FAQ comments, designer posts, etc.
- **B:<bird> <id>**: ruling attached to that bird in `wingsearch/master.json`

Precedence: printed card > card-specific ruling > RB/APX > general ruling. G20200716a
says the card beats the appendix. A ruling that contradicts RB is not applied
without the user's sign-off, and neither is one that cites a different product.

---

## 1. Components and information

1.1 **Bird deck**: 180 birds (`Set == "core"` in master.json). RB p.1 lists 170 birds
plus 10 Swift-Start cards, and RB p.3 says those 10 are shuffled into the deck
after the learning game. The deck order is hidden.

1.2 **Bird tray**: 3 face-up slots. Public.

1.3 **Bird discard pile**: face up; anyone may look through it at any time (G20201003).
Public, and *every* bird discard is public. That includes setup discards,
card→food bonus discards, end-of-turn discards, and failed hunts.

1.4 **Bonus deck**: exactly 26 cards, bonus.json `Set == "core"` **excluding id 1031**
("[Fan Made] Caprimulgiform Specialist"; wingsearch tags it core, but it is a fan card).
- The order is hidden.
- When the bonus deck runs out, the bonus discards are reshuffled into a new deck (APX p.12).
- **[DECIDED Q9]** The bonus discard pile is public.

1.5 **Goal tiles**: the 8 tiles pair up as goals.json `Goal`/`Reverse` does.
- 4 tiles are placed at random, each with a random side up (RB p.2 setup 5). Public.
- goals.json's `"1".."4"` fields are **not** points.

1.6 **Birdfeeder**: 5 dice. Each die's faces are invertebrate, seed, fish, fruit, rodent, and invertebrate/seed.
- The dice in the feeder are public.
- The dice outside the feeder are public, and only matter to §5.13 powers.

1.7 **Supply**: food and eggs are unlimited (RB p.7, p.8).

1.8 **Per player**:
- Public: player mat, 8 cubes, food tokens beside the mat (RB p.7), the birds on the mat with their eggs, cached food, and tucked-card count.
- Private: the hand of birds and the hand of bonus cards.
- A tucked card's identity never matters again, so only the count is tracked.

1.9 **Hand privacy**: RB p.2 allows either public or private hands. **[DECIDED Q3]**: hands are private.

## 2. Setup (RB p.2; APX p.2)

2.1 Shuffle the bird deck and fill the tray with 3 cards. Roll all 5 dice into the feeder.

2.2 Goal-board side is an engine option (RB p.2 step 4):
- **Green** (majority) is the default.
- **Blue** scores 1 point per item, max 5.

2.3 Place 4 random goal tiles, each random side up, for rounds 1–4. Shuffle the bonus deck.

2.4 Each player receives 2 bonus cards, 5 birds, and 1 food of each type.

2.5 Each player chooses what to keep (RB p.2 B, C):
- Keep k birds (0 ≤ k ≤ 5) and discard k food.
- Keep 1 of the 2 bonus cards.
- They may look at their bonus cards while choosing birds, and the reverse.
- **[DECISION]** In the rules these choices are simultaneous. The engine resolves them one player at a time, in seat order. Each player sees only their own deal, and every player's setup discards stay hidden until all players have chosen. They are then revealed together, which makes it equivalent to simultaneous choice.
- **[DECISION]** The choice is split into sub-decisions (each bird keep or discard, then the foods, then the bonus card), so the policy never sees a single 504-way choice.

2.6 First player is chosen at random. RB puts this as step D, *after* the keep
choices. **[DECIDED Q4]** The engine picks the first player *before* dealing, so
players know their seat order while keeping.

## 3. Round structure (RB p.4, p.11)

3.1 There are 4 rounds. Each player has 8, 7, 6, then 5 turns.

3.2 Turns go clockwise from the round's first player. Everyone gets the same number of turns.
- There is **no pass**: every turn is one of the 4 actions, and every habitat is always available (APX p.2).
- Play-a-bird is legal only if some bird can be fully paid for and placed.
- The other three actions are always legal, even if they would yield nothing.

3.3 End of round, in this order (RB p.11):
1. Remove the cubes.
2. Score the round's goal (§9).
3. Discard the tray and refill it with 3.
4. Pass the first-player token clockwise.

3.4 After round 4, end-game scoring (§10).

## 4. Turn: one of 4 actions (RB p.4, p.6–9)

4.1 Each habitat row has 5 slots. The leftmost exposed slot is column `c` = the
number of birds in that row (0..5). At c = 5 the cube goes on the 6th, bird-less space.

4.2 **Player mat**:
- ✓ = confirmed by SS or RB. `?` = confirmed by the user against the printed mat (Q1, 2026-11-30).
- The bonus columns are the conversion spaces.

| column c | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|
| forest dice | 1 ✓ | 1 ✓ | 2 ✓ | 2 ? | 3 ? | 3 ? |
| forest: may discard 1 bird → +1 die | – ✓ | yes ✓ | – ✓ | yes ? | – ? | yes ? |
| grassland eggs | 2 ✓ | 2 ✓ | 3 ? | 3 ? | 4 ? | 4 ? |
| grassland: may pay 1 food → +1 egg | – ✓ | yes ✓ | – ? | yes ? | – ? | yes ? |
| wetland cards | 1 ? | 1 ✓ | 2 ? | 2 ? | 3 ? | 3 ? |
| wetland: may discard 1 egg → +1 card | – ? | yes ✓ | – ? | yes ? | – ? | yes ? |
| egg cost to play a bird into column c | 0 ✓ | 1 ✓ | 1 ✓ | 2 ✓ | 2 ✓ | – |

### 4.3 Play a bird (RB p.6; APX p.2)

1. Choose a bird in hand and a habitat shown on it whose row has fewer than 5 birds.
2. Pay the column's egg cost, from any of your birds.
3. Pay the food cost from food beside your mat. Cached food cannot be used.
   - `+` means pay all of the listed food.
   - `/` means pay one of the listed options.
   - Wild means any food.
   - A no-food bird costs nothing.
   - **2-for-1**: any 2 tokens may stand in for any 1 food of the cost, as many times as needed (RB p.6). This applies to *every* bird play, including plays made through a power (G20200716b). It never applies to costs inside powers (G20190617).
   - **[DECISION]** Using 2-for-1 to pay a *wild* slot is legal but never better than paying 1 token, so the move generator can prune it.
4. Place the bird in the leftmost exposed slot.
5. Its WHEN PLAYED power resolves. It is optional and happens only after the cost is paid (G20210830b).
6. Pink powers triggered by the play (Kingbird/Kingfisher/Horned Lark, §5.6) resolve **after** the played bird's white power, including any chain it starts (B:Horned Lark 20200204a).
7. No row is activated (RB p.6).

### 4.4 Gain food (RB p.7)

1. The cube goes on forest column c. Take `dice[c]` food **one die at a time** from the feeder (§6).
   - The dual inv/seed face gives 1 token of either type.
   - Each take is its own decision. The player may stop early (G20200404).
2. If the column has the bonus, the player may discard 1 bird from hand to take 1 more die.
3. Pinks triggered by the action resolve: Loggerhead Shrike (G20200330).
4. Forest browns activate right to left, each one optional.

### 4.5 Lay eggs (RB p.8)

1. The cube goes on grassland column c. Lay `eggs[c]` eggs on **any combination** of your birds, including all on one bird, up to each bird's limit. Excess is lost, and the player may lay fewer.
   - RB p.8 and SS (P3 turn 4) both say "any combination of birds (or any one bird)".
   - **Rejected**: G20260814 cites a *Wingspan Pocket* comment and contradicts RB p.8.
2. If the column has the bonus, the player may pay 1 food to lay 1 more egg.
3. Pinks triggered by the action resolve: Avocet, Goldeneye, cowbirds, cuckoo. Then grassland browns activate right to left.

### 4.6 Draw cards (RB p.9)

1. The cube goes on wetland column c. Draw `cards[c]` birds one at a time. Each draw is either any tray card or the deck top. The player may stop early. There is no hand limit.
2. If the column has the bonus, the player may discard 1 egg from one of their birds to draw 1 more card.
3. Wetland browns activate right to left. No core pink power triggers on draw cards.
4. The tray is not refilled until the end of the turn.

### 4.7 End of turn

1. End-of-turn obligations resolve, in any order the player chooses (G20191010).
   - Black Tern family: "If you do, discard 1 card from your hand at the end of your turn".
   - An obligation exists only if at least 1 card was actually drawn by that power.
   - Obligations **stack**: a repeated Black Tern power adds a second discard.
   - An obligation that can't be met (empty hand) lapses (G20190908; B:Clark's Grebe, B:Wood Duck).
2. Refill the empty tray slots from the deck (RB p.9).
3. **[DECISION]** Step 1 comes before step 2. No source orders them, and the order affects only what is visible, not the composition of the deck (§7.2 reshuffles immediately).
4. Turn passes to the next player.

## 5. Bird powers (RB p.10; APX p.6–12)

5.1 **Colours** in core: 125 brown (WHEN ACTIVATED), 37 white (WHEN PLAYED), 12 pink
(ONCE BETWEEN TURNS), and 6 birds with no power.

5.2 **Optional**: every power is optional (RB p.10; G20220326), and anyone may
decline a benefit (G20221121b). **[DECIDED Q5]**: for predators, the only choice is whether to
activate. Once the power runs, a qualifying result is tucked or cached automatically and
counts as a success. A benefit cannot be declined after the reveal.

5.2a **[DECIDED Q11, 2026-11-30] Which declines the engine offers.**
- A decline is offered wherever declining can affect other players:
  - every recipient of an all-player or fewest-player feeder gain (hummingbirds, Hermit Thrush) may decline its die;
  - American Oystercatcher's WHEN PLAYED power is optional (yes/no).
- Pink powers are offered yes/no, and so are brown powers.
- A benefit that only helps its taker is applied without asking:
  - a named food from the supply;
  - a cache from the supply;
  - eggs on your own birds, including the "all players lay" eggs and the owner's optional second egg;
  - the other WHEN PLAYED powers.
- Declining those is legal, but it is never better and changes nothing for anyone else.
- Expansions: where an egg *can* be worse (a European "birds with no eggs" goal
  still to come, or a Lesser Whitethroat family bird), power-driven eggs become
  declinable egg by egg (RULES-EUROPEAN §EU-3.7, [DECISION] E17). Core-only
  games are unaffected.

5.2b **[DECIDED Q13]** A decision with exactly one legal step is applied
automatically (engine option `auto_forced`, on by default).

5.3 **Partial**: when gaining resources, a player may take only some of them (G20200404).
A power can be used even if its full benefit isn't possible (B:Lazuli Bunting 20220515).

5.4 **Costs inside powers** are mandatory and exact. If the cost can't be paid,
the power can't be used. Paying 2-for-1 is never allowed here (G20200423b, G20190617).

5.5 **Brown activation**: each brown bird in the row may activate once, right to left.
- **[DECISION]** The sequence is the row's birds as they stand when activation begins. A bird that moves out (§5.10) has already activated.
- No core power can put a bird into the row being activated.

5.6 **Pink powers**:

*Usage*
- The limit is per **bird card**: once between each of the owner's turns (G20190313). Two cowbirds can both fire.
- A pink never fires during its owner's own turn (G20200208).
- A pink still fires after the owner's last turn of the game (G20190205).
- Pinks are armed from the start of the game. Only the owner's own turn re-arms them; round end does not.
- **[DECIDED Q5]** *Declining* a trigger does not use up the power.

*Timing*
- Triggered by a basic action: resolves after the active player collects the mat resources and before the browns (G20200330).
- Triggered by a power: resolves as soon as that power finishes. The owner completes it before the active player continues the row (B:Horned Lark 20200204a; B:Black Vulture 20220209).
- Triggered by playing a bird: resolves after that bird's white power and any chain it starts (§4.3 step 6).
- Simultaneous triggers across opponents resolve in turn order, starting left of the active player (B:Black Vulture 20231030; APX p.6).

*Trigger table (core)*

| pink bird(s) | triggers on | does NOT trigger on |
|---|---|---|
| American Avocet, Barrow's Goldeneye, Bronzed Cowbird, Brown-Headed Cowbird, Yellow-Billed Cuckoo | another player **takes the lay-eggs action**, even if 0 eggs end up laid | eggs laid by any power, including "all players lay 1" (B:Brown-Headed Cowbird 20200411) |
| Loggerhead Shrike | another player takes the **gain-food action** and gains ≥1 rodent from it, the bonus die included | food gained from powers (B:Loggerhead Shrike 20190405) |
| Belted Kingfisher, Eastern Kingbird (wetland/forest, per card), Horned Lark (grassland) | another player **plays** a bird into that habitat, including plays through "play an additional bird" powers | movers (APX p.7) |
| Black Vulture, Turkey Vulture, Black-Billed Magpie | another player's **predator power succeeds**, including a predator power repeated by Catbird/Mockingbird/Hooded Merganser (B:Gray Catbird; G20210199a) | — these three birds are not predators themselves (B:Turkey Vulture 20211023) |

No core pink effect can trigger another pink power: none of them is a basic
action, a bird play, or a predator success.

*Pink effects*
- Avocet and Goldeneye "lay on another bird": not the pink bird itself, own mat only (G20200109a), star nests count.

5.7 **"Player(s) with the fewest …"**: everyone tied for fewest benefits (G20210830c).
- American Bittern and Common Loon: start with the active player and go clockwise (APX p.9).
- Hermit Thrush: the active player picks who goes first, then turn order (APX p.6).
  **[DECIDED Q14]** A recipient may decline only before resetting the feeder;
  after a reset they must take a die if one qualifies.
  **[DECIDED Q12]** Each tied player may decline their die, as with the
  hummingbirds. This overrides the Thrush ruling 20221112 ("the whole power
  then resolves") in favour of G20221121b.

5.8 **"All players" / "each player"**: players choose in turn order, then the
active player continues the row (G20260605). Starting player:
- Default: the active player, then clockwise (APX p.9, Canvasback family: "All players draw 1 from the **deck**", deck only).
- Anna's and Ruby-Throated Hummingbird: the owner picks who starts (possibly themselves), then clockwise.
  - Each player may use the all-same-face reset (§6.3), and the empty-feeder refill applies.
  - A player who declines does not get another chance (APX p.6).
- Pileated Woodpecker, Lazuli Bunting, Western Meadowlark: "All players lay 1 egg on any 1 [nest] bird. You may lay 1 egg on 1 additional [nest] bird."
  - Each player lays 1 egg on one of their own qualifying birds (star nests count).
  - The owner may lay a second egg, which must go on a **different** qualifying bird (B:Lazuli Bunting 20190406).
  - Any player may decline.

5.9 **Scope**: powers refer only to birds on the mat (G20230827, G03a), and only
to the owner's own mat unless they say otherwise (G20200109a).

5.10 **Movers** (Bewick's Wren and family): "If this bird is to the right of all other birds in its habitat, you may move it to another habitat."
- The bird must have no bird to its right in its row. It can move from any column, including the first (B:Song Sparrow 20220521a).
- It goes to the leftmost exposed slot of another row with fewer than 5 birds.
- No egg cost is paid (B:Loggerhead Shrike).
- Its eggs, cache, and tucks move with it.
- The action cube stays in the original row, and activation continues there (APX p.12; B:Bewick's Wren).
- A move does not trigger "plays a bird" pinks (APX p.7).
- It may move again on later turns (B:Blue Grosbeak 20221228).
- Habitat icons don't restrict moves (B:Chimney Swift 20201206b), which is moot in core because all 8 core movers can live everywhere.

5.11 **Repeaters**:

*Gray Catbird, Northern Mockingbird*: "Repeat a brown power on another bird in this habitat."
- The target may be left or right of the repeater (APX p.12).
- The target **re-runs its own power on itself**: costs are paid as its power says, and tucks, caches, and eggs land on the target (B:Gray Catbird).
- The target must be in the habitat *now*. If its condition fails (e.g. a mover is no longer rightmost), the repeat fizzles (B:Gray Catbird 20190307/20260319).
- A power already used this turn may be repeated, and the target still activates normally when the cube reaches it (B:Hooded Merganser).

*Hooded Merganser*: "Repeat 1 [predator] power in this habitat." It may target only a brown predator power (B:Hooded Merganser 20260111).

*Loop guard* **[DECIDED Q6]**: Catbird and Mockingbird in one row could otherwise
repeat each other forever, and no source addresses it. A repeat power cannot
target a bird whose power is itself a repeat power.

5.12 **Hunting** (wingspan predators): look at the **top card of the deck**, never the tray (G20220429).
- Wingspan strictly less than the threshold: tuck it. That is a success.
- Otherwise: discard it, face up (APX p.11).
- The deck is never empty at this point (§7.2; B:Red-Tailed Hawk 20241222). If deck and discard are both empty, nothing happens.
- **[DECIDED Q8]** The looked-at card is revealed to all players, whether it is tucked or discarded.

5.13 **Dice predators**: roll all dice **not in the feeder**. They stay out.
- If any die shows the named food, cache **at most 1** of it from the supply (APX p.11).
- With 0 dice outside, nothing is rolled (G20210830). At most 4 dice can be rolled, because an empty feeder refills immediately (G20200504).
- **[DECIDED Q5]** A matching die is cached automatically and is a success. This follows B:Black Vulture 20231229 ("when its element of chance produces the result"); B:Turkey Vulture 20211023's "gaining a benefit" always coincides under this rule.

5.14 **Caching**: cached food is worth 1 point and cannot be spent (RB p.10).
"Gain 1 [seed] from the birdfeeder … you may cache it": the gained token goes either to the supply or onto this bird (G20260503).

5.15 **Tucking**: no limit (G20200413). "Tuck … If you do, X": X requires the tuck (APX p.10).
"Discard 1 [food] to tuck 2 cards from the deck": the food must come from the personal supply, never from a cache (APX p.10).

5.16 **Drawing**: "Draw a card" with no source named lets each card come from the tray or the deck top (G20220429b; B:American Oystercatcher 20221123).
A drawn card is in hand immediately (G20221116).

5.17 **Eggs from powers**:
- Eggs must go on a bird with space (G20210830d).
- Several eggs from one power may go on the same bird, **unless the card says otherwise**: the "1 additional bird" powers (§5.8).
- Star nests match every nest type, independently for each use (APX p.8).
- "Lay 1 egg on each of your [nest] birds" includes the bird just played and star nests (APX p.8).
- Egg thieves (American Crow, Black-Crowned Night-Heron, Chihuahuan Raven, Common Raven, Fish Crow): the egg must come from one of your *other* birds (APX p.7).
- Common Raven's 2 wild food may be different types.

5.18 **Birdfeeder powers**:

*General*
- "Gain 1 [inv]" or "gain 1 [seed] from the birdfeeder" may use a die showing the **dual** face (APX p.6).
- A power "if available" may reset the feeder first (§6.3, APX p.6) and then completes.
- Power gains count as gaining from the birdfeeder for §6.

*"Gain all [X] that are in the birdfeeder"* (Bald Eagle: fish; Northern Flicker: invertebrate)
- **[DECIDED Q7]**: the player may reset once before the power begins (if eligible).
- Then they take every die currently showing X (and every dual die, for Flicker).
- A refill that happens during the power, because the feeder emptied, does not extend it.
- Without this rule, the per-take reset of §6.3 lets the Eagle loop.

5.19 **WHEN PLAYED**:
- **"Play an additional bird in your [habitat]"** (Downy Woodpecker and family):
  - The extra bird goes into the named habitat (House Wren: its own habitat; B:House Wren).
  - It must be able to live there.
  - It pays the food cost plus the egg cost of the column it actually lands in (B:Ruby-Crowned Kinglet 20201230), with 2-for-1 allowed.
  - Its white power resolves, so chains are allowed (B:Downy Woodpecker 20190309).
  - It triggers "plays a bird" pinks.
- **"Draw 2 bonus cards and keep 1"**: draw from the bonus deck and discard 1 (APX p.12).
- **Brant**: take whatever is in the tray, and never from the deck (APX p.9).
- **American Oystercatcher**: draw N+1 cards (each from the tray or the deck), revealed to everyone (B:American Oystercatcher 20200617/20201010/20250603).
  - Starting with the owner and going clockwise, each player takes 1.
  - The owner keeps the extra card.
  - Opponents may decline their pick. **[DECIDED Q7]** A declined card is discarded.
  - **[DECIDED Q7]** Card shortage (deck, discard and tray together hold fewer than N+1 cards): picks happen in order, and whoever comes last gets nothing.

5.20 **Green Heron**: trade 1 food for 1 food of a *different* type from the
supply. The traded food goes to the supply. Trading counts as spending (G20200712).

## 6. Birdfeeder (RB p.7; APX p.2, p.6; SS; G20240713)

6.1 The feeder holds 0–5 dice. Taking a food means removing one die.

6.2 **Refill when empty**: the moment the feeder reaches 0 dice, all 5 are rolled
back in, before anything else happens (G20200504).

6.3 **Optional reset**: if every die in the feeder shows the same face, the player may roll all 5 back in first.
- This includes a single die. The dual face is its own face.
- It applies when the player is **about to gain food from the feeder for any reason**.
- The option comes before **each** die taken, so a player can take one die, reset, then continue (G02g; SS "even in the middle of your turn").
- Exception: §5.18 "gain all".
- There is no other way to reroll (G20240713).

6.4 Dice outside the feeder are rolled only by §5.13 powers, and they stay outside.

6.5 **Chance model**: every roll is a chance event. Rolling n dice gives C(n+5, 5) face
multisets (252 for n = 5). The engine exposes the exact distribution and can also sample from it.

## 7. Bird deck and tray

7.1 The tray is refilled at the end of every turn (RB p.9). At round end it is
discarded and refilled with 3 (RB p.11).

7.2 **Reshuffle**: the moment the deck is **emptied**, the discard pile is shuffled
into a new deck (RB p.9 "If the face-down deck is ever emptied …"). It does not
wait until a card is needed. If both deck and discard are empty, draws take what exists.

7.3 Every deck draw, every look at the top card, and every reshuffle is a chance
event from the observer's point of view.

## 8. Bonus cards (APX p.4–5; BU; bonus.json)

8.1 **Points**: **[OPEN Q2]**: the VP values are confirmed against the printed cards, not taken from bonus.json. Known disagreements:
- Photographer, 6+ birds: bonus.json says 7, BU prints 6.
- Backyard Birder: bonus.json's tiers overlap ("5–6: 3; 6+: 6").
- Anatomist, 4+ birds: core and BU print 7. The Asia reprint prints 6, and a ruling calls the Asia version official.

8.2 **Qualification**:
- Comes from the per-bird columns in master.json.
- It is cross-checked in code against the APX p.4 keyword lists (Photographer, Anatomist, Cartographer, Historian) and the exclusion rulings: Redstart, Burrowing Owl, and Horned Lark are not Anatomist; Canvasback is.
- Name mismatch: bonus.json says "Omnivore Specialist", while APX and the master.json column say "Omnivore Expert".

8.3 **Scoring rules**:
- Count only birds **on the mat**, except Visionary Leader, which counts birds in hand.
- Egg cards (Breeding Manager ≥4 eggs, Oologist ≥1) count eggs at game end.
- Food cards: a bird qualifies if the food appears in its cost; `/` costs count for each food shown, whatever was actually paid; the wild icon counts only for Omnivore Expert.
- Food Web Expert: the cost is invertebrate only.
- Habitat specialists: the bird's *only* habitat is that one.
- Ecologist: birds in the habitat with the fewest birds, scored once even if habitats tie; an empty habitat gives 0.
- Wingspan cards: Large Bird is >65 cm, strictly; Passerine is ≤30 cm.
- Backyard Birder: printed points ≤ 3.

8.4 "Draw 2 bonus cards, keep 1": the discard goes to the bonus discard pile
(public, Q9). The bonus deck reshuffles when exhausted (APX p.12).

## 9. End-of-round goals (RB p.11; APX p.3)

9.1 There are 16 goal sides (8 tiles):
- Birds in [forest / grassland / wetland].
- Eggs in [forest / grassland / wetland].
- Eggs on [platform / bowl / cavity / ground] birds (star counts).
- [Platform / bowl / cavity / ground] birds with ≥1 egg, counting birds and not eggs (star counts).
- Sets of eggs: the minimum of the three habitats' egg counts (G20190122).
- Total birds.

The tile pairings follow goals.json.

9.2 **Green** scoring:

| round | 1st | 2nd | 3rd |
|---|---|---|---|
| 1 | 4 | 1 | 0 |
| 2 | 5 | 2 | 1 |
| 3 | 6 | 3 | 2 |
| 4 | 7 | 4 | 3 |

4th and 5th place score 0. A player needs ≥1 of the item to score.

**Ties**: the tied players occupy their place and the places below it. Each gets
the sum of those places' points divided by the number of players tied, rounded down.
The next place is skipped. RB p.11's example: a tie for 1st on 5/2/1 gives 3 each, and nobody is 2nd.

Players with 0 can never share a place with a player who has ≥1, so how they are
ranked never changes any score.

9.3 **Blue** scoring: 1 point per item, max 5.

9.4 Goals are scored at round end, against the mat as it stands then.

## 10. Game end (RB p.5; APX p.2)

10.1 Score = printed bird points + bonus cards + goal points + 1 per egg + 1 per
cached food + 1 per tucked card.

10.2 Ties: most unused food (tokens beside the mat) wins. If still tied, the
victory is shared (RB p.5). **[DECIDED Q10]** In the training target, tied winners split the win equally.

## 11. Questions

Decided by the user on 2026-11-30:
- **Q1**: the mat table in §4.2 is correct.
- **Q4**: seat order is known while keeping.
- **Q5**: predators decide at activation, and results are automatic.
- **Q6**: a repeat power can't target a repeater.
- **Q7**: the Eagle/Flicker and Oystercatcher proposals are adopted.
- **Q8**: hunted cards are public.
- **Q9**: bonus discards are public.
- **Q10**: shared wins are split.
- **Q11**: declines are offered where they affect others (§5.2a).
- **Q12**: Hermit Thrush recipients may decline.
- **Q13**: forced moves are auto-applied.
- **Q14**: a recipient who resets the feeder must then take a die if one qualifies.

Still open:

| # | Question | Status |
|---|---|---|
| Q2 | Bonus card VPs: Photographer 6+, Backyard Birder tiers, Anatomist 4+ | user is reading the printed cards |

