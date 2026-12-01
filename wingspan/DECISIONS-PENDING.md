# Decisions made while the user was away

The user asked for the expansions to be finished overnight. Wherever a rule was
ambiguous, the most rule-faithful reading was implemented and recorded here for
review. Each entry gives the question, the options, the choice, and the sources.


## European expansion (RULES-EUROPEAN.md)

Sources: EE = `WS_EE_Rulebook_r4.pdf`; B:<bird> <id> = wingsearch master.json
ruling; G<id> = wingsearch general.json; N:<bird> = the bird's appendix note.

### E1. Is "honey" a Photographer keyword? (§EU-1.5)
- Options: (a) yes, as EE p.2 prints; (b) no, per the later ruling.
- Chosen: (b). B:European Honey Buzzard 20201009 / G20201009 say honey stopped
  being a keyword with the Oceania rulebook; wingsearch's column agrees. Only
  European Honey Buzzard is affected.

### E2. "Choose 1 other player. For each action cube on their [row] ..." (§EU-2.2)
- Birds: Dunnock, Eurasian Magpie, Hooded Crow (grassland); Greater Flamingo
  (wetland). Also Carrion Crow / Griffon Vulture ("any 1 player including
  yourself ... for each predator").
- Options: (a) the player chooses the other player; (b) the engine picks the
  player with the largest count.
- Chosen: (b). The benefit only grows with the count and may always be taken
  in part (N:Hooded Crow "up to the number of action cubes"; RULES-CORE §5.3),
  so a smaller count is never better. Saves a meaningless branch.

### E3. Does stolen food count as "gained" for European Robin? (§EU-3.1, §EU-3.3)
- Options: (a) yes; (b) no.
- Chosen: (b). The cards say "steal", not "gain". Effects worded "gain" count,
  including "gain ... and cache it" (Coal Tit, Northern Gannet) and the food
  received from Green Heron's trade.

### E4. Spending [seed] cached on Coal Tit / Eurasian Nuthatch (§EU-3.2)
- Options: (a) the player chooses supply or cache for every [seed] spent;
  (b) supply first, cache only when the supply has none.
- Chosen: (b). The two differ only by moving 1 point (cached) against 1
  supply token (tie-break, food-in-supply goal), and the supply-first state
  can still spend the cache later. A real choice would multiply every payment
  decision. Flag for review if the food-in-supply goal edge matters.

### E5. Order of end-of-turn effects (§EU-3.4, §EU-3.5)
- The active player's own obligations (keep 1 of the held-aside cards, then
  Black Tern discards) resolve first; then other players' "at the end of their
  turn" pink effects (Tree Sparrow family's die, Snow Bunting's draw), in turn
  order from the active player's left; then the tray refill (B:Snow Bunting
  20191229: before the refill). No source orders the first two.
- Keeping a held-aside card before Black Tern discards is never worse (G20191010
  lets the player order them; keeping first only adds options).

### E6. Tree Sparrow / Golden Oriole: when is the pink decided? (§EU-3.4)
- Options: (a) Yes/No at the trigger (the gain-food action), die at the end
  of the turn; (b) decide at the end of the turn.
- Chosen: (a). B:Eurasian Tree Sparrow 20200725: the power "counts as used"
  even when nothing is gained, i.e. it is used at the trigger.

### E7. Timing of "another player tucks a card" pinks (§EU-3.4)
- Options: (a) right after each tucked card; (b) when the power that tucked
  has finished.
- Chosen: (b), following RULES-CORE §5.6 / G20200330 (a pink triggered by a
  power resolves after that power). One window however many cards
  (B:European Goldfinch 20200531). For a bird played on top of another
  (§EU-7.1) or paid with cards (§EU-7.2), the windows open in the order tuck,
  predator, then "plays a bird"; no source orders different triggers of one
  event.

### E8. Two held-aside activations in one turn (§EU-3.5)
- A repeated Great Crested Grebe draws two batches. Options: (a) keep 1 per
  batch; (b) keep 2 from the combined pile.
- Chosen: (b) (simpler state; differs only in which 2 cards may be kept).

### E9. Is placing a sideways bird sideways optional? (§EU-4.1)
- Options: (a) always sideways when 2 spaces are free; (b) Yes/No.
- Chosen: (b). Every power is optional (RULES-CORE §5.2, G20220326), and here
  declining can be better (room for more birds), so Q11's auto-apply does not
  fit.

### E10. Sideways birds and Behaviorist columns (§EU-6.1)
- Chosen: a sideways bird belongs to both columns it covers (as for the
  filled-columns goal, N:Long-Tailed Tit "both spaces are filled").

### E11. Eurasian Magpie: which food on which bird? (§EU-7.3)
- Chosen: all of it as [seed] on your first Coal Tit / Eurasian Nuthatch if
  you have one (spendable later, B:Eurasian Nuthatch 20200812), else on the
  Magpie. Cached food scores 1 point anywhere; nothing in core or European
  reads cached food by type or bird otherwise, so every other choice is
  dominated.

### E12. Round-end (teal) power order and declines (§EU-2.1)
- Each player picks their next teal bird or Stop (decline the rest). All
  orders are offered: teal powers interact (a Yellowhammer's new bird, tucks
  before discards, eggs before Goldeneye's count), so no canonical order.
- Counts-double birds have no decision (never worse).

### E13. Alternative costs in "play another bird" powers (§EU-7.1, §EU-7.7)
- Chosen: Common Buzzard family may be played on top, and Bonelli family may
  pay with cards, when played by Moorhen / Goldcrest / Treecreeper /
  Yellowhammer / core "play an additional bird" powers. G20200511: an
  asterisk alternative cost counts as the "normal food cost".

### E14. The victim of a steal may decline the die (§EU-3.1)
- Applies Q11 (the die affects other players). The steal itself is not a
  benefit, so the victim has no say in it (G20221121b).

### E15. Pruned (dominated) choices (§EU-7.4–7.7)
- Paying for "play another bird" when no bird could then be played there.
- Discarding food for a round-end tuck (Common Swift family) when no card is
  left to tuck for it.
- Thekla's Lark with no room on itself.
- Lesser Whitethroat / Black Redstart: habitats with no bird.
- Tuck/cache/lay-on-several-birds powers: Stop only after the first one (the
  decline is the power's offer).

### E16. Audouin's Gull with only 1 card left anywhere (§EU-7.6)
- Chosen: that card is tucked (the tuck is the power's point; nothing to keep).


## Oceania expansion (RULES-OCEANIA.md)

Sources: OE = `WS_OE_Rulebook_r9.pdf`; B:<bird> <id> = wingsearch master.json
ruling; G<id> = wingsearch general.json; N:<bird> = the bird's appendix note.

### O1. The faces of the Oceania die (§OC-1.4)
- The OE p.1 image shows nectar/fruit, nectar/seed and rodent faces only.
- Chosen: invertebrate, fish, rodent, invertebrate/seed, nectar/fruit,
  nectar/seed (the core die with seed → nectar/seed and fruit → nectar/fruit).
  **Please check against a physical die**: it changes every feeder
  probability (`ids::OCEANIA_DIE`).

### O2. Adjacency of a sideways (European) bird (§OC-1.8)
- Options: (a) adjacent through both spaces it covers; (b) only its first space.
- Chosen: (a), consistent with E10 (a sideways bird is in both columns).

### O3. "Choose a food type" powers and nectar (§OC-2.1)
- Bluethroat / Common Nightingale: "choose a food type; all players gain 1".
- Options: (a) nectar may be chosen; (b) only the 5 core foods.
- Chosen: (a): nectar is a food type, and the rulebook makes the [wild] icon
  include nectar everywhere (OE p.2). Green Heron's trade may also give or
  receive nectar (B:Spangled Drongo 20220509 assumes trading for nectar).

### O4. Which spent-nectar space for nectar spent on a power (§OC-2.3)
- OE p.3: "the row that you activated that turn".
- Chosen: the row of the bird whose power spends it (the activated row for
  brown powers, the played row for white powers); outside the owner's turn
  (pink, round-end and game-end powers) there is no activated row, so the
  bird's own row is used.

### O5. The Oceania mat values (§OC-3.1)
- Read from the mat image on OE p.1 (rendered at 1200 dpi): gains
  1/2/2/2/3/4 in every row; forest card→die in columns 1, 3, 4, 5; grassland
  card-or-food→egg ×1 in columns 1, 3, 5 and ×2 in column 4; wetland
  egg-or-nectar→card in columns 1, 3, 4, 5; reset (any food) in forest and
  wetland columns 2 and 4. Column 6 has no conversion.
- **Please confirm against a printed mat** (as Q1 was for the core mat).

### O6. Paid resets that are pruned (§OC-3.3)
- Paying a food to reset a feeder whose dice all show one face: the free
  reset of RULES-CORE §6.3 does the same before the first die → pruned.
- Paying to reset the tray when no card is left to refill it → pruned.

### O7. "/" costs on the food-cost goals (§OC-5.1)
- OE p.11: a "/" cost "only counts as one food".
- Chosen: a "/" cost counts 1 if it shows at least one of the goal's foods,
  whatever was paid; [wild] and [nectar] icons never count.

### O8. Counts-double birds and the Oceania goals (§OC-5.2)
- Chosen: they count 2 on the goals that count birds (beak left/right,
  birds worth ≤ 3 points), not on cubes or food icons (as §EU-5.2).

### O9. Emu's distribution order (§OC-7.1)
- Chosen: the remainder is handed out one token at a time in non-decreasing
  seat order (handouts commute), so each distribution is reached once.

### O10. Masked Lapwing's procedure (§OC-7.1)
- N:Masked Lapwing: dice are removed as food is gained, a dual die gives
  both types, at most 1 per type, no reroll during the power.
- Chosen: the player takes one die at a time; each die taken must give at
  least one type not yet gained (it gives all its new types); the player may
  stop. If the feeder empties it refills (§6.2) and the power ends (as Q7).

### O11. Spangled Drongo timing (§OC-7.1)
- Chosen: like the European tuck pinks (E7), the window opens when the power
  or action that gained the nectar has finished; one window however many
  players gained. Stolen nectar is not "gained" (E3). Receiving nectar from
  Red-Winged Parrot or Emu-like gifts is gained (B:Red-Winged Parrot 20201206).

### O12. Who knows a given card (§OC-7.2, §OC-8.1)
- Pink-Eared Duck / Green Pygmy-Goose give a card drawn from the deck.
- Chosen: the giver and the receiver know it; nobody else (`Player::seen`).

### O13. Galah: may the chosen player decline the [seed]? (§OC-7.4)
- Chosen: yes (Q11: taking a die changes the feeder for everyone). You tuck
  2 either way (B:Galah 20240115).

### O14. Blyth's Hornbill is optional at the choice (§OC-7.4)
- A WHEN PLAYED power with a cost (all eggs of a bird): offered with a Stop,
  unlike cost-free white powers (Q11).

### O15. Australian Ibis's 2 cards are public (§OC-7.4)
- The discard pile is public, so which 2 cards left it (and which one did
  not come back) is known to all. The kept card is public in hand or tucked.

### O16. Resets before a die after the power's own reset (§OC-7.5)
- Tawny Frogmouth, White-Bellied Sea-Eagle, Laughing Kookaburra,
  Black-Shouldered Kite reset the feeder, then take a die. Chosen: the
  general "reset when uniform" before taking a die still applies (as
  §EU-3.6 for Bullfinch); "gain all" powers (Black Noddy, Grey Shrikethrush,
  White-Faced Heron) take no second reset (Q7).

### O17. Copy-power loop guard (§OC-7.7)
- Superb Lyrebird and Tūī may copy each other (B:20210417b); with Gray
  Catbird / Northern Mockingbird a loop is possible.
- Chosen: a copy made by a copy power may not copy another copy power; a
  repeat power may not target a copy power (extends Q6).

### O18. Copying Coal Tit (§OC-7.7) — simplification, not modelled
- B:20210199b: the copier keeps Coal Tit's "spend cached seed" ability until
  the end of the turn. The engine caches the seed on the copier but does not
  make it spendable. Affects only a copier that copies Coal Tit / Eurasian
  Nuthatch and then wants to spend that seed the same turn.

### O19. Australian Raven / Crested Pigeon (§OC-7.8)
- "Cache up to N from your supply": the player picks the foods one at a time
  (non-decreasing type) and may stop at any point. Caching beats keeping
  food (a point vs. a tie-break), but which foods stay can matter for a
  later game-end play.

### O20. Australian Magpie is all or nothing (§OC-7.8)
- Chosen: using the power discards 1 egg from every qualifying bird (the
  game-end pick is the decline). Per-bird choice would only matter for
  egg-based bonus cards.

### O21. Southern Cassowary and the replaced bird's tucked cards (§OC-7.9)
- The engine stores only a count of tucked cards per bird, not which cards.
- Chosen: the replaced bird's tucked cards leave play (`GameState::tucked_lost`)
  instead of going to the discard pile; this matters only if the deck later
  runs out and the discard pile is reshuffled. A replaced sideways bird
  leaves the Cassowary sideways (as for §EU-7.1 play-on-top).

### O22. Eggs other players lay through your power (§OC-7)
- Brolga ("they lay 1"), Princess Stephanie's Astrapia, Noisy Miner ("all
  other players may lay 1"). B:Brolga 20221121 says the player may decline.
- Chosen: no decline is offered (Q11: a self-only benefit); the player picks
  the bird. Note: with the European "birds with no eggs" goal an egg can
  hurt; flag if Q11 should be revisited.

### O23. Caps on "any number" discards (§OC-7)
- Korimako, Peaceful Dove, Stubble Quail, Kelp Gull, Kea, Black Noddy,
  Crimson Chat: no more discards are offered than the effect can use (room
  on the bird, cards or bonus cards left). Discarding for nothing is
  dominated.

### O24. Black-Shouldered Kite with no room (§OC-7.5)
- Chosen: giving the rodent away is still offered (it changes another
  player's supply, so it is not a dominated path in the DESIGN §3.1 sense).

### O25. Nectar gained during the game end (§OC-2.2)
- Nectar is discarded at step 2 of the last round end, before game-end
  powers. Nectar gained afterwards (e.g. Red Wattlebird played by Gould's
  Finch) is not discarded again; it counts for the tie-break.

### O26. Red-Winged Parrot's options (§OC-7.8)
- "Lay 2 eggs on this bird or gain 2 dice": the egg option is offered only
  when there is room (as many as fit); otherwise the dice are forced.

### O27. Sacred Kingfisher and its owner's own pinks (§OC-7.1)
- Its success opens "another player's predator succeeds" pinks for every
  player except its owner and the active player (B:Sacred Kingfisher
  20241223: not the active player's).
