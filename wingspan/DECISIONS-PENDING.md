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

### E4. Spending [seed] cached on Coal Tit / Eurasian Nuthatch (§EU-3.2) — revised
- Options: (a) the player chooses supply or cache for every [seed] spent;
  (b) supply first, cache only when the supply has none; (c) supply first,
  with a choice whenever both hold [seed] and the choice can matter.
- First chosen: (b). Review: not dominance-safe, because of the food-in-supply
  goal.
- Now chosen: (c). Paying from the cache costs 1 point and keeps 1 supply
  token. Points outrank the tie-break (most unused food). Otherwise a larger
  supply is never better: steals take from the supply, and Eurasian
  Nutcracker only moves supply [seed] into caches, which the cache already
  is (it scores the same or less). So the choice is offered only while a
  "food in supply" goal is still to be scored (`goals[round..]`), as a
  `SeedSource` yes/no right after the payment (Yes: the supply token comes
  back and a cached [seed] goes). Without such a goal, payments are as before.
- Not modelled: a steal's victim gains a die, so a larger supply could in
  theory attract a steal the player wants. Treated as negligible.
- Revised again (review): the cache's point is not safe, and the supply can
  score. `seed_source_matters(s, p)` is now also true
  - with Asia in the game: Winter Feeder scores food in the supply at game
    end, and cached [seed] does not count (B:Winter Feeder 20250524). Not
    narrowed to holders of the card (bonus cards can still be drawn);
  - while a bird that can discard the cache is not known to be out of reach:
    Common Buzzard family (played on top of the caching bird, its cached food
    is discarded, §EU-7.1) if it can live in the caching bird's habitat;
    Southern Cassowary (replaces a forest bird, §OC-7.9) if the caching bird
    is in the forest. Out of reach = on any mat or publicly tucked. Only
    public information is used, so legal steps never depend on hidden cards
    (determinization-safe); a card in the discard pile still counts (it can
    be reshuffled).
- Options considered: keep the narrow condition and log the gap (cheaper,
  but wrong whenever the player later covers the caching bird); offer always
  (simplest, but offers a dead choice once all such birds are placed).
  Chosen: the widened condition. Cost: one more yes/no per such seed
  payment; bench throughput unchanged within noise. Changes the European
  fuzz totals (intended).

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
  Revised (review): an egg payment (Short-Toed Treecreeper) is not pruned
  while an egg can hurt (E17), because discarding an egg can be worth it on
  its own under a "birds with no eggs" goal. The play then offers only Stop.
  Revised again (review 2): a [nectar] payment to Common Moorhen is never
  pruned when Oceania is in the game: spent nectar goes to the spent-nectar
  space of the wetland (§OC-2.3) and counts for the nectar majority, so it
  has value with no bird to play.
- Stop after the payment of a pay-then-play power (Moorhen family,
  Magpie-Lark): pruned unless no bird can be played (review; `PlaySrc::Paid`).
  Stopping after paying is dominated by not paying, which the brown offer
  already allows. Revised (review 2): not dominated after a payment with
  value of its own (`payment_stands_alone`: [nectar]; an egg while an egg
  can hurt). The play is then an ordinary optional one (`PlaySrc::Extra`),
  Stop always offered.
- Other "pay, then play another bird" powers checked for the nectar case:
  Goldcrest (a card) and Short-Toed Treecreeper (an egg) cannot pay nectar;
  Magpie-Lark (Oceania, yellow) pays forest eggs at the game end, where no
  egg can hurt (E17); Small Minivet / Trumpeter Finch (Asia) and the core
  "play an additional bird" powers have no payment. Only Common Moorhen is
  affected.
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
- Review: the same applies to the tray reset of Australian Shelduck family
  (`TrayPrep`). With deck and discard empty, a reset only puts the same 3
  cards back, so it is now pruned there too.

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
- Re-examined (review): the card reads "they … gain a [seed], if there is
  one". Options: (a) compulsory when a [seed] die is there; (b) declinable.
  Kept (b). "If there is one" makes the gain conditional on a die being
  there, not compulsory. Every power is optional for its user (RULES-CORE
  §5.2), and a benefit given to another player may be taken in part
  (§5.3). The core all-player feeder gains (hummingbirds, Hermit Thrush) let
  each recipient decline under Q11/Q12 for the same reason.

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
- Re-checked (review 2): the Cassowary is not a sideways bird, and no source
  covers replacing one. Options: (a) it takes the replaced bird's place
  whole, sideways, covering both spaces (current); (b) it covers one space
  and the second becomes an empty space between birds. Chosen: (a). The card
  puts it "in its place", and the closest official rulings say a bird put in
  a sideways bird's place goes sideways and covers both spaces (B:Common
  Buzzard 03b, B:Grey Heron 20200218). (b) would leave a hole the rules never
  otherwise create (the leftmost empty space would be mid-row, changing
  action strength and the next bird's column), which the engine cannot
  represent. So it counts for both columns, like a covering Buzzard. Tested
  (`cassowary_replacing_a_sideways_bird`).

### O22. Eggs other players lay through your power (§OC-7) — revised
- Brolga ("they lay 1"), Princess Stephanie's Astrapia ("you both lay 1"),
  Noisy Miner ("all other players may lay 1"). B:Brolga 20221121 says the
  player may decline.
- First chosen: no decline (Q11: a self-only benefit).
- Now chosen (review): Brolga's chosen player and Noisy Miner's other
  players may always decline (Stop): the ruling and the printed "may" grant
  the choice, and the card or ruling outranks the Q11 default. Astrapia stays
  forced, except while an egg can hurt (E17), when every power-driven egg may
  be declined.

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

### O28. Q11 offers for Oceania powers whose use affects others (§OC-7.1, §OC-7.4)
- Masked Lapwing (white): its reset rerolls the shared feeder. Chosen:
  offered yes/no (`OfferWhite`), like Oystercatcher.
- Red Wattlebird (white): its [nectar] opens other players' Spangled Drongo.
  Chosen: offered when another player (not the active one) has an unused
  Drongo, otherwise automatic as before.
- Welcome Swallow (white): its deck tucks open European tuck pinks (European
  Goldfinch, Snow Bunting). First chosen: offered when another player has
  such an unused pink, otherwise automatic. Revised (review 2), for
  consistency with E18 (European Goldfinch is offered because its tuck also
  shrinks the deck): always offered (unless copied, A6). Shrinking the shared
  deck can affect others (when it runs out, the discard pile is reshuffled),
  so Q11's "can affect any player's score" holds. The alternative (treat
  deck shrinkage as negligible and offer Goldfinch only when a tuck pink
  could fire) was rejected as less faithful to Q11. Every other automatic
  deck tuck was checked: all sit inside a power that is already offered
  (brown offers, pinks, teal / yellow picks, counted discards). Australasian
  Pipit is yellow: the yellow pick is already its decline.
- Masked Lapwing (review 2): gaining [nectar] opens another player's
  Spangled Drongo, so while another player (not the active one) has an
  unused Drongo, a [nectar] dual die may be taken for its other food only
  (`Step::Die(face, other)`; `Die(face, Nectar)` takes both). Offered only
  when both foods are new to the power (taking the die for nothing is not a
  gain).
- Spangled Drongo (pink, review item 4): its [nectar] could open another
  Drongo. It is offered under the same condition, which never holds in
  practice because the deck has one Drongo.
- Options considered: always offer (simpler, but a decision with no effect
  on anyone when no pink can fire); never offer (contradicts Q11).


## Review fixes (European review, Oceania review)

### E17. Power-driven eggs when an egg can hurt (RULES-EUROPEAN §EU-3.7)
- Q11's premise "an egg on your own bird is never worse" is false while a
  "birds with no eggs" goal is still to be scored. RULES-CORE §5.3 /
  G20200404: a player may take part of a benefit.
- Condition chosen (`power::egg_can_hurt`): European in play, before the
  game end, and either a BirdsNoEggs goal in `goals[round..]` (the current
  round's goal counts until its round end has scored), or a Lesser
  Whitethroat / Black Redstart (round end: "a habitat with no eggs") on the
  player's mat or in their hand. Not modelled: such a bird the player could
  later take from the tray or deck. The condition is per player, not per
  bird: an egg on a bird that already has eggs is also declinable (it can
  still matter if eggs are later paid away).
- Game-end (yellow) eggs never qualify: no goal is left to score.
- When it holds, every power-driven egg may be declined egg by egg:
  - `LayNest` eggs of "all players lay" (owner and opponents; the owner's
    "no" to his own egg still lets the others lay), the owner's second egg,
    the egg after a tuck, Turtle Dove / Snowy Owl egg options, Brolga,
    Astrapia, Noisy Miner;
  - eggs on several birds (Bobolink family, Red-Legged Partridge,
    White-Breasted Woodswallow's row): `LayPick`, birds in slot order (they
    commute);
  - several eggs on one bird (Thekla's Lark, Horsfield's Bushlark, Dunnock,
    Common Goldeneye, Noisy Miner's 2, Black-Shouldered Kite's 3,
    Red-Winged Parrot's 2, Southern Cassowary's 4):
    `LaySome`, one egg at a time;
  - Eleonora's Falcon: after a successful roll (still a predator success);
  - core LayThis-after-tuck (Yellow-Headed Blackbird family);
  - Pheasant Coucal: offered (`OfferPink`) instead of automatic.
- Laying none is not offered where the power's own yes/no or pick just asked
  for this power (brown / pink / teal / yellow). It would repeat that "no".
  It is offered for white powers, after a tuck or a roll, and for eggs given
  through another player's power.
- Unchanged: brown "lay 1 on this/any bird" (the offer is the decline),
  "discard N for N eggs" (the count is chosen), the lay-eggs action (it
  already may stop).
- When the condition is false (always in core-only games), eggs are laid
  without asking as before. Core fuzz totals are identical.

### E18. European Goldfinch is offered (§EU-3.4)
- Its deck tuck opens other players' tuck windows and shrinks the deck, so
  declining can affect others (Q11). Chosen: `OfferPink` (yes/no), no longer
  automatic.
- Review 2: the same rule ("shrinks the deck" affects others) now applies to
  Welcome Swallow's deck tucks, which are always offered (O28 revised).

### E19. Tuck windows and already-queued pinks (§EU-3.4, E7 addendum)
- The tuck windows open at the next power boundary. That boundary can be an
  `OfferPink` / `PinkAuto` already queued for the same event: the "plays a
  bird" pinks of a bird played on top or paid with cards, or predator pinks.
  The tuck windows then resolve before those queued pinks. No source orders
  pinks of different triggers of one event. Documented, not changed.

### E20. Turn-bookkeeping invariants (`invariants.rs`)
- Added, not a rules decision. At a turn boundary and outside turns (round
  end, game end) these are all empty or zero: `pending_tuck`,
  `pending_nectar`, `eot_pink`, `turn_gained`, `aside` / `aside_keeps`,
  `eot_discards`; at a boundary `drawn` is empty too. `eot_pink` is never set
  on the active player. Held-aside cards always carry a keep. `drawn_owner`
  matches every pending drawn-card choice and `DrawDeck { Drawn(p) }`.
- To make these hold, round end now clears `turn_gained` (nothing reads it
  there), and EndTurn clears `aside_keeps` whose draws found no card.



## Asia expansion, birds and rules only (RULES-ASIA.md)

Sources: AR = `WS_Asia_Rulebook_r9.pdf`; AA = `WS_Asia_Appendix_r7.pdf`;
B:<bird> <id> = wingsearch master.json ruling; G<id> = wingsearch
general.json; N:<bird> = the bird's appendix note.

### A1. What of the Asia box applies to a standard game (§AS-1.2, §AS-1.3)
- AR p.2: "no new rules to learn in this expansion unless you're playing in
  Duet or Flock mode", plus the new bird powers in AA.
- Chosen: the 90 birds and the 11 new bonus cards join a standard game.
  Left out: everything Duet (map, tokens, the 12 red-cornered goal tiles,
  which are all of Asia's goals.json tiles, Duet round end), everything
  Flock (6-7 players), the 2 Automa bonus cards. The box's mats, dice, tray
  and goal mat are core copies.
- The reprinted Photographer / Cartographer / Anatomist are not added: AR
  p.15 says the originals can be discarded, so one copy of each stays (core
  VP; RULES-CORE Q2 is still open: the Asia Anatomist prints 6 for 4+ birds).
- The core Historian stays: AR p.16 only suggests leaving it out.
- Options: (a) also add the reprints as extra cards (two Photographers in the
  deck); (b) replace the core cards by the reprints when Asia is in play.

### A2. White-Browed Tit-Warbler and Anatomist (§AS-1.7)
- AA p.2: "The Azure Tit, Willow Tit, and White-Browed Tit-Warbler do not
  qualify for the Anatomist card: in this case, 'tit' comes from an Old
  English word". "brow" is on the same page's body-part list; wingsearch
  marks the bird Anatomist.
- Options: (a) not Anatomist (the sentence names the bird); (b) Anatomist
  through "brow" (the sentence is only about "tit").
- Chosen: (a), the explicit statement. **Please check.** Also corrected in
  `tools/gen_cards.py`: Coppersmith Barbet is not Photographer (AA p.2,
  wingsearch says it is) and Desert Wheatear is Anatomist (B:Desert Wheatear
  20240909, wingsearch says it is not).

### A3. Push-your-luck dice (§AS-3.2)
- Brahminy Kite, Forest Owlet, Purple Heron, White-Throated Kingfisher.
- Food returned on a miss: the card says "all food cached here this turn",
  AA p.10 "cached by this bird during the current activation". Chosen: the
  activation (AA's clarification); they differ only if the power runs twice
  in a turn.
- Which food is cached when several of the power's foods show: chosen
  [rodent], then [fish] (Pellet Dissector counts them; nothing else reads
  the type of food cached on these birds). No choice is offered.
- Predator success: when the activation ends with its food kept (a stop or
  the third success). A miss is not a success.

### A4. Eurasian Eagle-Owl / Marsh-Harrier cards are revealed (§AS-3.3)
- Options: (a) public, as hunted cards (Q8); (b) private to the owner until
  discarded or tucked.
- Chosen: (a). The decision to draw again depends on the total, which the
  other players would check. A star wingspan counts as 0 ("any positive
  length", the smallest; sums are whole centimetres).

### A5. A bird moved to a neighbour's mat (§AS-3.6)
- Spotted Dove, Blue Rock-Thrush. Its tucked cards are discarded
  (B:Spotted Dove 20240111); the engine does not know which tucked cards are
  behind which bird, so they leave play (`tucked_lost`), as in O21.

### A6. Rose-Ringed Parakeet (§AS-3.9)
- The decline is offered at the copy pick (Stop at the neighbour choice); a
  copied power that is otherwise offered yes/no (Oystercatcher, Masked
  Lapwing, Hoopoe, Red Wattlebird / Welcome Swallow's O28 offers) then runs
  without a second offer.
- Alternative-cost powers (Common Buzzard family, Bonelli's Eagle family,
  Southern Cassowary) are not offered: they do nothing for a placed bird
  (B:Bonelli's Eagle 20250514). **Not modelled**: AA p.12 lets the
  Parakeet be paid with a copied alternative food cost; that needs the copy
  chosen before paying.
- A copied sideways power: offered only if the copied bird could be placed
  in the Parakeet's habitat (AA p.12 excludes Grey Heron); the Parakeet may
  then go sideways.
- Loop guard: the Parakeet never copies another Parakeet (as O17).

### A7. Common Myna and the copy-loop guard (§AS-5.7)
- O17 extended: Myna may copy a copy power (Tūī, Lyrebird, another Myna)
  but that copy may not copy a copy power; repeat powers never target the
  Myna. B:Common Myna 20260628 (copying a Myna still copies from the left
  player's grassland) holds: the copy is "as if printed on" our Myna.

### A8. Greater Adjutant / Indian Vulture reveal (§AS-3.8)
- N:Indian Vulture: the neighbour reveals their bonus cards "to you".
- Chosen: revealed to everyone (`bonus_public`). It is the game end; only
  other game-end powers can still use the information.

### A9. Great Indian Bustard / Red-Crowned Crane (§AS-3.7)
- The scored bonus card is shown (public). Crane's "[wild]" per point is
  cached as [rodent]: only Pellet Dissector reads cached food by type and it
  counts [rodent], so any other type is never better.
- Revised (Asia review): Red-Crowned Crane is optional (`ScoreBonus` offers
  Stop when `swap`): it discards the scored card, so declining can be
  strictly better (a card worth 0 now and 7+ at game end). G20220326: every
  power is optional. Great Indian Bustard stays forced: it keeps the card
  and only caches (0 or more points), never worse, and touches no other
  player (Q13 / Q11 self-only benefit). Its choice of card is still offered.

### A10. Where cached food goes (§AS-5.2)
- Large-Billed Crow ("on any bird"), House Crow ("each bird in this row"),
  Sri Lanka Blue-Magpie ("each of your other birds"). Cached food scores 1
  wherever it is, except [seed] on Coal Tit / Eurasian Nuthatch (spendable)
  and [fish] on Great Cormorant (can be moved back to the supply).
- Chosen: the player picks the foods (non-decreasing type; how many is free);
  the engine places [seed] / [fish] on those birds when eligible, otherwise
  on another bird (Large-Billed Crow: on itself). Brown Shrike / Great
  Hornbill's food goes on the first bird of the habitat (no difference).
- Revised (Asia review): Blue Rock-Thrush and Spotted Dove (brown: move to a
  neighbour's mat, discarding cached food, §AS-3.6) lose a cache if they
  move later, so a bird that keeps it is never worse. Options: (a) the
  engine prefers a bird that keeps it; (b) offer the choice. Chosen: (a), a
  dominance rule: `cache_target` picks a bird that wants the food, else a
  plain bird that keeps it, else any bird that keeps it, else any; Great
  Hornbill / Brown Shrike's `CacheOpt` picks the first bird of the habitat
  that keeps it. Large-Billed Crow caches on itself (it does not move).

### A11. Grandala's "laid an egg on this bird this turn" (§AS-3.10)
- Tracked per mat slot for the active player's turn (`laid_turn`), any
  source of egg; a copy (Common Myna) tests the copier (N:Grandala).

### A12. Verditer Flycatcher (§AS-3.10)
- N: the [invertebrate] may be gained from the feeder "before or after
  activating"; once per turn.
- Chosen: activated without one, it waits for the rest of the turn; the
  first later [invertebrate] from the feeder gives the [fruit] at once. Only
  one [fruit] per turn however often the power runs (repeat, copy). Counts:
  the gain-food action, the bonus die, any power taking a die ("gain";
  not Willow Tit's "cache ... from the birdfeeder").

### A13. Crested Lark's [seed] (§AS-5.3)
- N:Crested Lark: "The seed must come from your supply not from a bird's
  cache." B:Coal Tit 20200116 / B:Eurasian Nuthatch 20201010b: seed cached on
  those birds may be spent at any time, power costs included.
- First chosen: the Coal Tit rulings (card rulings outrank the appendix
  note, and the note is about ordinary caches). Zebra Dove's card says "from
  their supply": supply only.
- Revised (Asia review): the note is specific to this bird and says
  exactly the opposite of the general rule, so it is the more specific
  source and wins over the general Coal Tit rulings. Now: Crested Lark's
  [seed] comes from the supply only (usable only with a supply [seed]; no
  `SeedSource` choice).

### A14. Common Tailorbird's group (§AS-5.3)
- The player picks a nest type, then a maximal contiguous group of that
  type. Groups whose birds with room are a subset of another group's are
  not offered: at the game end an egg is never worse (no goal is left), so
  they are dominated.

### A15. Going over the egg limit (§AS-3.5)
- Asian Koel / Violet Cuckoo only. A bird with no nest never receives; a
  nested bird with limit 0 may (B:Violet Cuckoo 20221230). Elsewhere the
  over-full bird has no room. Invariants allow limit + 3 with Asia.

### A16. Philippine Eagle's rerolls (§AS-5.5)
- Chosen: no decision. Only "at least 3 [rodent]" matters, keeping a
  [rodent] never hurts, and the bonus draw is never worse than none (a kept
  bonus card scores 0 or more), so rerolling every non-[rodent] die until 3
  show is never worse. The feeder is reset afterwards in every case.

### A17. Mandarin Duck / Ruddy Shelduck (§AS-5.4)
- Keep, then tuck, then give (they commute); all mandatory once used
  (N:Mandarin Duck). The given card is known to giver and receiver (O12).

### A18. Smew (§AS-5.4)
- Tucked cards chosen in ascending id (they commute); with fewer than 2
  cards drawn, all are tucked (the tuck is the power's cost).

### A19. Crested Ibis / Spoon-Billed Sandpiper payments (§AS-5.6)
- Other players from the owner's left; resources in a fixed order (food
  type, then egg slot, then card id), a Stop before the first declines; food
  from the supply only (B:Crested Ibis 20221210); [nectar] to the [wetland]
  spent space (N:Crested Ibis). Not offered when no bonus card is left to
  draw.

### A20. Small Minivet / Trumpeter Finch (§AS-5.7)
- Only the named food or 1 egg may be ignored (B:Small Minivet 20221226a
  overrides AA's [wild]). The choice (`PlayIgnore`, Yes = egg, No = food) is
  asked only when both are possible and change the cost. A "/" cost showing
  the named food becomes free (the requirement is the one ignored).

### A21. Little Egret / Plumbeous Redstart (§AS-5.4)
- The other players' cards are shown (B:Plumbeous Redstart 20221207), so a
  kept card is public in hand and a failed one goes to the discard pile.

### A22. "Roll any die" (§AS-3.1)
- Chosen: the player chooses feeder dice one at a time (faces
  non-decreasing; they commute) and then "the rest from outside" (Stop),
  legal only with enough dice outside. A feeder emptied by the choice is
  refilled before the roll instead of after it (B:Forest Owlet 20221216
  says after): the power's dice and the feeder's are independent, so the
  outcome distribution and every later decision are the same, and the
  engine never shows a decision with an empty feeder.
- Choosing feeder dice affects the other players (the feeder), so the
  choice is offered, not optimised away (Q11).

### A23. Order of "all players" / "each player" powers (§AS-3.11)
- Turn order from the owner (G20260605), owner included where the card says
  all/each (AA p.10); "other players" from the owner's left. Each may
  decline (Olive-Backed Sunbird, Sarus Crane, Zebra Dove, Brown Shrike,
  Great Hornbill, Frogmouth / Auklet's card discard). Golden / Green
  Pheasant, Rock Pigeon, Ibisbill, Indian Peafowl, Himalayan Monal give
  self-only benefits: applied (eggs declinable only when an egg can hurt).
- Revised (Asia review): the receivers' benefits are self-only, but the
  power's owner gives opponents something, so using the power affects
  others (Q11 / RULES-CORE §5.2a; G20220326: activating any power is
  optional). The brown ones (Green Pheasant, Rock Pigeon, Himalayan Monal)
  are already offered by the brown offer. The white ones are now offered
  yes/no (`OfferWhite`, like Oystercatcher): Golden Pheasant (`AllLayN`),
  Ibisbill (`AllDrawGainPlus`), Indian Peafowl (`AllDraw2Plus1`), Crested
  Ibis and Spoon-Billed Sandpiper (`BonusDraw2OthersPay`). A copied one
  (Rose-Ringed Parakeet) runs without a second offer (A6).
- Himalayan Monal (review): the owner's egg is declinable while an egg can
  hurt (`Decline::IfHurt`, E17), as for Black-Naped Oriole: the brown offer
  declines everyone's [seed] too, so it cannot stand in for "seeds, no egg".

### A24. Eurasian Hoopoe (§AS-5.1)
- Offered yes/no (it takes food from the neighbours: Q11). Each robbed
  neighbour then gains 1 [wild] of their choice (self-only, no Stop), left
  neighbour first.

### A25. Great Hornbill (§AS-5.4)
- Each player chooses the [forest] bird to tuck under (it matters for
  "birds with tucked cards"), then whether to cache the [fruit].
- Fixed (Asia review): a player with no card in hand still gets the
  "and/or cache 1 [fruit]" choice (the tuck frame now hands over to the
  cache choice when it has nothing to offer). The [fruit] avoids a bird that
  may move away (A10).

### A26. Black Drongo / Red-Wattled Lapwing (§AS-5.3)
- At least 1 tray card (the brown offer is the decline), ascending id; the
  egg comes before the refill (they commute).

### A27. Desert Wheatear / White-Browed Tit-Warbler with Oceania dice
- A nectar face gives [nectar] or its other food (nectar is a food type,
  as O3).

### A28. Satyr Tragopan with no room (§AS-5.3)
- Still offered: giving a card changes another player's hand, so it is not a
  dominated path (as O24).
