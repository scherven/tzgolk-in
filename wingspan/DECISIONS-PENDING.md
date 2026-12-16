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


## Americas expansion (RULES-AMERICAS.md)

Sources: AE = `WS_AE_Rulebook_r12.pdf`; INS = `WS_Amer_InsertPaper.pdf`;
HB = `wingsearch/hummingbirds.json`; B:<bird> <id> = wingsearch master.json
ruling; G<id> = wingsearch general.json. The Americas birds have no appendix
notes; AE pp.9–10 are the only clarifications.

### M1. What a standard game with Americas includes (§AM-1.2)
- Included: the 111 birds, the hummingbird module (garden, overlays, tracks,
  40 hummingbird cards), the 5 goal tiles, the 8 bonus cards, the new
  round-end order (INS).
- Left out: the Automa material (Charm Champion), the optional "shorter
  game" variant (AE p.7, one cube fewer: optional, not a rule; trivial to add
  as a `Config` option if wanted), Duet-map interplay (Duet not implemented).

### M2. The seven "X" one-of costs (§AM-1.9)
- Ferruginous Pygmy-Owl, Firewood-Gatherer, Grassland Sparrow, Inca Tern,
  Red-Breasted Meadowlark, Red-Crested Cardinal, Rufous-Collared Sparrow mark
  their cost with "X" instead of "/" in master.json.
- Options: (a) "/" (pay one of the foods); (b) something else.
- Chosen: (a). `Total food cost` is 1 for all seven, which only fits "/". The
  printed cards are not available to confirm (the rulebook does not show
  them). Please confirm from the cards.

### M3. Hummingbird track sides (§AM-1.4)
- The game has 5 double-sided tracks with different [hummingbird] icon
  layouts; only 2 sides are printed in the rulebook (AE p.2 setup picture;
  AE pp.4–5, the same side twice).
- Options: (a) draw each player's side from the 2 known sides; (b) random
  permutations of the 5 column patterns (0/4, 1/6, 2/8, 3/10, 3/10) seen on
  both known sides; (c) one fixed side.
- Chosen: (a): it never invents a layout; (b) would. Players may get the
  same side (the real game gives 5 different ones). `data::TRACK_SIDES` is a
  table: adding the other 8 sides from the physical tracks is a data change.
  **Please read the 10 sides off the tracks.**

### M4. Is the hummingbird action optional? (§AM-2.2)
- AE p.4 describes it as part of the turn ("you will take a hummingbird
  action"); it never says "may".
- Options: (a) mandatory; (b) optional (Stop at the attract/return choice).
- Chosen: (b). Q11: declining can affect others (attracting takes a
  hummingbird another player may want; returning changes the garden) and
  can matter to the player (Ecolodge Owner punishes uneven tokens; an empty
  hummingbird space counts for Rufous-Naped Wren / Southern Lapwing; G20200404
  lets a player take less of a benefit). Extra actions from [hummingbird]
  spaces are optional too ("take another hummingbird action" is a benefit).
- **Revised (review fix 16)**: (a) mandatory. AE p.4 says the action is
  taken ("you will take a hummingbird action ... attract or return"); Q11's
  decline policy covers benefits, not the actions of a turn. The row-end
  action is now taken whenever an attract or return is possible (no Stop);
  with nothing to attract (empty garden and deck) it is skipped. Extra
  actions from [hummingbird] track spaces stay optional (a benefit, as
  before). The forest "row" benefit (a die from the shared feeder) may now be
  declined (Q11, review fix 19); the other row benefits (egg: E17 when it
  can hurt; card) are unchanged.

### M5. "Hummingbirds are birds" in the other sets' powers (§AM-2.7)
- AE p.6: a hummingbird counts as a bird in its habitat for anything that
  counts birds; an empty hummingbird space is an empty space of the habitat.
- Applied to: "fewest birds in [habitat]" (core), Ecologist, Plains-Wanderer
  family, Brazilian Merganser family, Desert Finch, Stork-Billed Kingfisher,
  Least Seedsnipe (birds); the Great Crested Grebe family (European "per
  empty space in this row"), Rufous-Naped Wren, Southern Lapwing (empty
  spaces). Hummingbirds take no egg, tuck or cache and have no nest, so no
  adjacency, column or nest power can use one.

### M6. Hummingbirds in the other sets' goals and bonus cards (§AM-4.2, §AM-5.1)
- Birds with no eggs: counted (a bird with 0 eggs). Filled columns: the 3
  hummingbird spaces form a column of the mat (AE p.2 picture), so they count
  when all 3 hold a hummingbird. Birds worth ≤ 3, white or no power, even
  points: counted (0 points, white). Beak goals: HB's beak column. Data
  Analysts: the hummingbird is the first bird of its row, smaller than all
  (1 cm, since 0 means a wild star wingspan). Rangers: the first bird, worth
  0. Ethologist: a white bird in its row. Behaviorist: the hummingbird
  column is all white, so never 3 colours. Bonus flags: HB's columns.
- Options considered for filled columns: (a) count the hummingbird column;
  (b) only the 5 printed columns. Chosen (a), the literal reading of "it
  counts as a space in that habitat"; low impact either way.

### M7. Hummingbird-goal eligibility and blue values (§AM-4.4)
- AE p.8 says players with 0 or negative values may score the [group] goals
  "as long as they've moved up the track at least once". Hummingbird Points
  is described separately.
- Chosen: the same rule for Hummingbird Points (any token moved), since its
  value is negative for everyone at the start. A negative value ranks below
  0. Blue sides: the token's / best token's point value, clamped to 0..5 (a
  never-moved token counts 0).

### M8. Canonical hummingbird choices (§AM-2.4)
- Returning onto an empty garden space: all empty spaces are equivalent, so
  only the first is offered.
- When either column of a return (returned / covered group) is finished,
  choosing the finished one lets the player move any other token — a superset
  of the other choice — so the engine goes straight to "move any token".

### M9. Group-restricted attracts (§AM-6.1)
- Golden-Headed Manakin family: "attract or return 1 [group] hummingbird".
- Options: (a) attract from the garden tops of those groups only; (b) also
  allow a deck draw (whose group is unknown).
- Chosen: (a): a blind draw cannot guarantee the group.

### M10. Bat Falcon (§AM-6.1)
- "Look at 2 hummingbirds from the deck. If either are a type of hummingbird
  you have, tuck 1 behind this bird."
- Chosen: "type" = group of a hummingbird on your mat; the 2 cards are
  revealed to everyone (as hunted cards, Q8); the tuck is automatic (Q5), the
  lowest id when both qualify (only which card goes to the hummingbird
  discard differs). The tucked hummingbird is a tucked card (B:Bat Falcon
  20260213a): 1 point, counts for "birds with tucked cards".

### M11. "Another player resets the birdfeeder" (§AM-6.10)
- Who resets: the player whose decision caused the reroll (a Reset step, a
  die that emptied the feeder, a power that rerolls), tracked as
  `GameState::actor`; for Galah, the chosen player who resets.
- What it showed: the foods of every face right after the roll; a dual face
  shows both of its foods.
- When: the windows open when the resetting action or power finishes (like
  tuck windows), with the foods seen right after each roll (AE p.10: later
  gains do not matter).
- Resets during round-end (teal) powers trigger nothing (§EU-2.1). The setup
  roll is not a reset by a player.
- The Caracara's success (it is a predator) does not open other players'
  predator pinks: no pink power triggers another (as in core).

### M12. Fire-Fronted Serin and hummingbirds (§AM-2.7)
- "1 egg per bird to its left": the hummingbird space is left of column 0.
  Chosen: it counts.

### M13. Keel-Billed Toucan / White-Tipped Dove (§AM-6.4)
- "Choose up to 3 birds with [food] in their food cost; cache 1 on each."
  Self-only; cached food is 1 point anywhere. The engine caches on the first
  3 qualifying birds, birds that may move away (Spotted Dove family) last (as
  A10). No decision.

### M14. Food type of a choice cache (§AM-6.4, §AM-6.10)
- Ferruginous Pygmy-Owl ("cache 1 [invertebrate] or [rodent]") and
  Yellow-Headed Caracara cache [rodent] when allowed: only Pellet Dissector
  reads cached types and it counts [rodent].

### M15. Rufous Hornero's placeholder eggs (§AM-6.8)
- One stack per habitat on the first empty space; a second Hornero adds to it
  (moving it to the current first empty space if a bird left the row). A
  bird moving onto it, or a sideways bird covering it, pushes it to the next
  empty space; with none left it is discarded (AE p.9 covers only the case
  with a space left). A bird played there uses them toward its egg cost and
  they are discarded (B:Rufous Hornero 20260211).

### M16. Southern Screamer (§AM-6.3)
- "Tuck 1 [card] from your hand behind this bird, or discard 1 tucked [card]
  from behind this bird to draw 3 [card]."
- Options: (a) tuck 1 (nothing else), or discard 1 tucked card to draw 3;
  (b) either cost, then draw 3.
- Chosen: (a): the comma splits the alternatives; (b) would make "tuck 1 to
  draw 3" far stronger than every similar wetland bird (Scarlet Ibis: tuck 1
  to draw 1). No ruling. The discarded tucked card leaves play (the engine
  does not know which card is behind which bird; as O21/A5).

### M17. Ferruginous Pygmy-Owl's tucked card is shown (§AM-6.4)
- Its wingspan must be under 75 cm, so it is shown (as Plumbeous Redstart,
  A21) and tucked face up for everyone's knowledge.

### M18. Titicaca Grebe (§AM-6.2)
- B:Titicaca Grebe 20260226: each player looks at the remaining cards in
  turn. Chosen: offered yes/no (it gives others bonus cards, Q11); the drawn
  cards are revealed to everyone before the first pick and the kept ones are
  public (simpler than tracking who saw which remaining cards; the cards
  pass through every player's hands anyway). With fewer cards drawn (bonus
  deck and discard exhausted), the later players get none.

### M19. Great Kiskadee family and the hummingbird action (§AM-6.6)
- The cube moves to the new habitat; the row's hummingbird action is taken on
  the new habitat's hummingbird space (the cube "reaches" it there).

### M20. Canonical orders (§AM-6.5)
- Firewood-Gatherer's egg moves in non-decreasing slot order (they commute).
  Southern Lapwing's egg/card choices are free (a card drawn can inform the
  next choice).
- **Revised (review fix 18)**: Southern Lapwing may stop early (G20200404:
  a player may take less of a benefit). Stop is offered when only cards
  remain possible (cards shrink the shared deck, Q11) or when an egg can hurt
  (E17, `egg_can_hurt`); with room for a harmless egg here, stopping is
  dominated by the egg and is not offered.

### M21. Yellow Warbler (§AM-6.3)
- Offered yes/no (Q11). Every other player, from the owner's left, draws 2
  from the deck, keeps 1 and gives 1 (known to giver and receiver,
  `GameState::gift`). The owner then draws 2 and keeps 2 of the received and
  drawn cards (in ascending id; they commute); the rest are discarded face up.
  With fewer cards (deck exhausted), as far as possible.

### M22. Sunbittern (§AM-6.3)
- Every player keeps 1 of their 4 (mandatory; "add 1 to their hands"); the
  owner may tuck 1 of the rest; other players' discards are face up.

### M23. "Gain [wild]" and nectar (§AM-6.4)
- Great Curassow and Oilbird's food may be [nectar] (as every "[wild]" gain,
  O3/M24); Little Tinamou and Red-Billed Scythebill exclude it as printed;
  Red-Headed Barbet may take [nectar] if another player has some.

### M24. Nectar without Oceania (§AM-1.6)
- AE p.7: nectar is wild for bird costs and "any food" payments, never for a
  named food; without Oceania it is not discarded at round end and spent
  nectar is not placed on the mat (no nectar majority).

### M25. The shorter-game variant
- Not implemented (optional variant, AE p.7). See M1.

### M26. Copies (§AM-6.7)
- Blue-Black Grassquit: any other player's [grassland]. Nanday Parakeet: any
  habitat of the right neighbour, after the tuck. Both are copy powers for
  the loop guards (Q6, O17): repeaters never target them, and a copy made by
  a copy power may not copy another copy power. Great Kiskadee's family is
  never a repeat/copy/Toco Toucan target (it would do nothing).
- **Fixed (review fix 15)**: the Parakeet's copy now carries the depth the
  Parakeet was activated at (`PFrame::TuckHand::depth`): a Parakeet copied by
  a copy power (Grassquit, Lyrebird, Tūī, Myna, ...) copies at depth 1 and so
  may not copy another copy power (O17). An uncopied Parakeet still may.

### M27. Toco Toucan (§AM-6.7)
- "Activate any or all brown powers in this row, in any order": each bird's
  power at most once, chosen one at a time, Stop any time.

### M28. Common Pauraque (§AM-6.1)
- WHEN PLAYED "all players may attract 1": offered yes/no (as A23), then the
  owner chooses the first player; each may decline.

### M29. Neotropic Cormorant / Magnificent Frigatebird (§AM-6.10)
- "All players gain 1 [fish]" includes the active player; "you both draw"
  gives the active player a card. Both are offered (they help the active
  player too).

### M30. Hooded Siskin / Blue-Headed Parrot (§AM-6.3)
- The drawn card is revealed (its cost decides the outcome); [wild] icons do
  not count as [seed] or [fruit].

### M31. Scarlet Ibis (§AM-6.3)
- The optional tray reset is offered only while a card can refill the tray.

### M32. Wattled Jacana (§AM-6.3)
- Refill: only the empty tray slots (B:Wattled Jacana 20260520); "if you do"
  needs one. The trade takes a tray card first, then puts a hand card (not the
  one just taken) face up into that slot.

### M33. Limpkin (§AM-6.4)
- A tray card discarded this way leaves an empty slot until the end of the
  turn (as every tray draw).

### M34. Great-Tailed Grackle (§AM-6.3)
- One decision: the deck (1 card) or a first hand card (then up to 2 more, in
  ascending id).

### M35. Inca Tern (§AM-6.3)
- At most as many discards as cards can be drawn (discarding for nothing is
  dominated); discards in ascending id.

### M36. A negative total score (§AM-3.4)
- The track starts at -15; a total below 0 (only possible very early) is
  reported as 0 (scores are unsigned elsewhere). Final scores are never near 0.

### M37. Attracting from the deck (§AM-2.3)
- A chance event over the hummingbird deck (no order, as the bird deck);
  when it runs out its discards are reshuffled at once (AE p.5).

### M38. Crested Oropendola (§AM-6.1)
- Any token above START may move down; then 2 cards are tucked from the deck.

### M39. Tropical Royal Flycatcher (§AM-6.4)
- The given [invertebrate] is gained by the recipient (it opens nothing in
  Americas; giving is not spending, G20210101).

### M40. Muscovy Duck / Andean Cock-of-the-Rock (§AM-6.1)
- Choosing the round-end power is its "yes"; the second action of "up to 2"
  may be declined.

### M41. "Play another bird in this column" (§AM-6.9)
- Only into an empty space: the Common Buzzard family (on top of a bird) and
  Southern Cassowary (in place of one) alternatives are not allowed. A
  sideways bird may be placed there if 2 spaces are free.

### M42. Powers that give other players food, and Spangled Drongo (§AM-6.4, §AM-6.10; review fix 20)
- Great Curassow and Oilbird give other players the chosen food. With
  [nectar] chosen, that opens Spangled Drongo for players other than the
  active one. Chosen (Q11, as O28 / Red Wattlebird): when another player (not
  the active one) has an unused Drongo, the food choice also offers Stop
  (no one gains); otherwise unchanged (no decline).
- Savanna Hawk ([invertebrate]/[rodent]) and Neotropic Cormorant ([fish])
  can never give [nectar], so no Drongo opens: unchanged (automatic).

### M43. Hummingbird Counter after a token moves down (§AM-5; review fix 17)
- "[hummingbird] spaces reached or exceeded": Crested Oropendola moves a
  token down. Chosen: a space once reached stays counted (the card counts
  what the token reached, not where it ends); `Player::track_max` keeps each
  token's highest space. A token moved down and up again does not count a
  space twice.

### M44. Variable Seedeater with no neighbour room (§AM-6.5; review fix 21)
- With no room on either neighbour, the first [seed] buys nothing; paying it
  and declining the second is dominated by not using the power (DESIGN
  §3.1). Chosen: in that case using the power pays both [seed] for the egg
  here at once (the power is usable only with 2 [seed] and room here). With
  a neighbour that has room, unchanged (yes/no for the second [seed]).


## Promo packs (RULES-PROMOS.md)

Sources: US / CA / UK / NZ / EU / AA = the pack rules sheets
`WS-Fan_Rules_{USA,Canada,UK,NZ,Europe,AsianAvians}`; B:<bird> <id> =
wingsearch master.json ruling.

### P1. How the packs are grouped (§PR-1.1)
- Options: (a) one `Config.sets` bit per pack; (b) one bit for all promos.
- Chosen: (a). The sheets present each pack on its own, and `Set::Promo*`
  already existed. `--sets promos` takes all six.

### P2. Does a pack require another set? (§PR-1.2)
- Options: (a) require Oceania for nectar birds, European/Oceania/Asia for
  teal/yellow powers; (b) no requirement.
- Chosen: (b). The sheets say nectar birds work without nectar (CA p.2, NZ
  p.1–2, AA p.3) and point to the Asia rulebook for teal/yellow powers. Any
  promo game runs the round-end and game-end power phases.

### P3. Historian (§PR-1.5)
- UK, EU and AA "recommend removing" Historian. Chosen: keep it (a
  recommendation, not a rule). Flip by excluding bonus id 12 if wanted.

### P4. Several cards discarded at once: which is on top? (§PR-2.4)
- Options: (a) the player orders them; (b) a fixed order.
- Chosen: (b), highest id on top. Only Common Crane, Ivory Gull and Herring
  Gull read the top; an extra ordering decision on every multi-card discard
  would cost far more than it gains.

### P5. Black-and-White Warbler's "opposite side" of a die (§PR-2.5)
- No available source prints the dice layout. **Provisional**: core die
  invertebrate–fish, seed–rodent, fruit–invertebrate/seed; Oceania die
  nectar/fruit–nectar/seed (and the core pairs for its other faces). Please
  confirm from a physical die (`power_promos::opposite`).

### P6. An unknown top of the discard pile (§PR-2.4)
- After a shuffle (Variable Oystercatcher) or when the last 4 discards have
  all left the pile, the top is not tracked. Chosen: a chance event reveals a
  uniformly random card of the pile when a power needs it.

### P7. "Cache 1 [wild]" with no type given (§PR-6.3)
- Crested Tit, Broadbill, Yellow-Billed Magpie, Varied Thrush ([inv] or
  [fruit]). Chosen: cache [rodent] (Pellet Dissector counts it; as M14 / A3);
  Varied Thrush caches [inv] (nothing reads [inv] vs [fruit] caches).

### P8. American Wigeon (§PR-6.2)
- Order: the owner first, then clockwise; each may decline (Stop). The
  owner's deck tuck happens only if the owner tucked from hand ("If you do").

### P9. Dovekie: "choose any 1 player" (§PR-6.6)
- Only the count of game-end birds matters, so the engine takes the player
  with the most (as E2).

### P10. Western Yellow Wagtail "counts double" (§PR-3.2)
- Doubled: bonus cards that count birds with a quality (flags, eggs ≥ n,
  tucked cards, full nests) and Ecologist (its habitat holds one more bird,
  B:Western Yellow Wagtail 20260716). Not doubled: cards scoring structures
  (columns, runs, nest sets/types) or food (UK p.1: eggs and food on it are
  not doubled). Not doubled before the game end.

### P11. Daurian Jackdaw (§PR-3.3)
- The round's goal becomes "no goal" (`goals[r] = NoGoal`), the tile is a
  1-point marker on the bird (lost if the bird is covered or replaced, like
  cached food). `turns_in_round` now counts "no goal" rounds (identical for
  Oceania, which has one such tile). Copied in a later round, the copier
  caches that round's tile.

### P12. California Scrub-Jay and "that card" (§PR-4.2)
- Two Scrub-Jays cannot both tuck the same card: the first in turn order
  gets it; food and eggs come from the supply for each.

### P13. Known deck top capacity (§PR-2.2)
- 6 known cards; beyond that the deepest is forgotten (stays in the deck).

### P14. Given bonus cards (§PR-3.4)
- The giver knows the card while it stays in another player's hand
  (`Player::gave_bonus`); the third player does not.
- **Fixed (review W3)**: the knowledge now ends when the card leaves the
  receiver's hand (discarded, passed on, given again by Western
  Capercaillie / Magenta Petrel / Black Robin): every giver's bit is cleared
  (`GameState::bonus_left_hand`), and a new giver's is set. Before, a giver
  kept "knowing" a card that had been discarded and redrawn by anyone.
- **Fixed** (determinized fuzz): Magenta Petrel names the card to give in its
  frame before choosing the recipient. The others' observation no longer
  shows which card (it is private to the giver until given), and a
  determinization for another seat moves the frame's card with the card it
  redeals (before, the card could be given from where it no longer was).

### P15. Spending promo caches (§PR-2.6)
- Supply first, then Coal Tit / Pine Grosbeak [seed] (with the E4 choice),
  then Kiwi [inv], then Ivory Gull (powers only), then Rock Ptarmigan (birds
  only). No source choice for the promo caches. Not modelled: preferring the
  cache to keep supply food for a food-in-supply goal or Winter Feeder.

### P16. Great Spotted Kiwi and egg costs (§PR-2.6)
- "Whenever there is an egg on it": with the NZ pack, a bird's food is paid
  before its egg cost, so the Kiwi's last egg can pay the egg cost after its
  [inv] paid the food (one payment). Only games with the NZ pack change order.

### P17. South Island Saddleback (§PR-2.1)
- Caches every food spent except [nectar], which stays on the spent-nectar
  space (it scores there). Only if the Saddleback is still on the mat.

### P18. Ivory Gull's food (§PR-2.6)
- Pays bird-power costs (discard food to do X, Moorhen's payment, Whip-Poor-
  Will's 2 food), never a bird's cost (B:Ivory Gull 20260128, 20260210).

### P19. American Cliff Swallow (§PR-6.4)
- "Each bird in this bird's row and column": itself once.

### P20. Greater Spotted Eagle and star wingspans (§PR-6.2)
- A flightless bird adds 0 cm to the total (wild, NZ p.3: the most favourable).

### P21. "You may copy" (§PR-2.8)
- A Yes/No after the card is discarded / tucked (copying can affect others).

### P22. Scarlet Tanager's other players (§PR-6.3)
- Each chooses [inv] or [fruit]; gaining is self-only, so not offered as a
  decline (Q11).

### P23. Marsh Warbler targets (§PR-2.8)
- Not Western Yellow Wagtail (a scoring rule, not a resolved power), not
  another Marsh Warbler (loop guard, as O17). Neighbours: left and right.

### P24. Prairie Falcon (§PR-6.2)
- The player chooses the tray tuck or the feeder [rodent] (both predator
  successes).

### P25. Western Screech-Owl's first roll (§PR-2.5)
- Rolling all dice in the feeder is a reset (B:Laughing Gull 20251202): it
  opens reset pinks with what it showed; the final reset does too.
- **Fixed (review D3)**: "what it showed" is every food on the rolled dice
  (the Americas reset pinks read them, e.g. "if [x] is shown"); before, only
  the cacheable [inv]/[rodent] were recorded. The roll's outcome carries all
  shown foods whenever reset pinks are in play (`shown_mask`); caching still
  takes only [inv]/[rodent].

### P26. Rufous Hummingbird (§PR-6.5)
- Drawn face up and drafted like Titicaca Grebe ([DECISION] M18); offered
  (Q11). Variable Oystercatcher and Indian Paradise Flycatcher are offered too.

### P27. Steppe Eagle (§PR-6.5)
- The bonus discard pile is public (Q9), so the 3 cards drawn and the one
  kept are public.

### P28. Garden Warbler covered by the bird it played (§PR-2.1)
- B:Garden Warbler 20260324 says the eggs are still laid: 1 on the new bird,
  and 1 on Garden Warbler only if it is still on the mat.

### P29. Mountain Quail (§PR-6.4)
- The chosen face's dice leave the feeder (to the outside); an emptied feeder
  refills at once, as after taking the last die.
- **Fixed** (determinized fuzz): "at once" now precedes the egg choice that
  follows when an egg can hurt (the choice was offered with an empty feeder).

### P30. Common Wood Pigeon (§PR-6.3)
- With all dice showing one face the feeder may be reset first (§6.3); after
  a reset a pair is still needed.

### P31. Indian Paradise Flycatcher's second time (§PR-6.1)
- Only the owner; applied automatically (self-only), the egg declinable when
  an egg can hurt (E17).

### P32. Black Robin (§PR-3.4)
- The owner draws 2 into hand; then each player from the owner passes 1
  bonus card left (a card received may be passed on); then the owner
  discards 1.

### P33. Eurasian Siskin's 2 eggs (§PR-6.4)
- The giver may split them over 2 birds (each egg declinable when it can hurt).

### P34. Merlin (§PR-4.1)
- Tucks behind flocking birds are detected by comparing each player's tucks
  behind flocking birds with the last window. A tucked card removed and
  another added in the same power would be missed (no promo or expansion
  power does both).

### P35. "Caches for any reason" (§PR-4.1)
- Every cache (power, pink, round end, hunt) goes through `power::add_cache`
  / `note_cache`. Daurian Jackdaw's goal tile is not food (AA p.2).

### P36. Greater Snow Goose's moves (§PR-6.4)
- Canonical: moves in (source, target) order; a source never receives and a
  target never gives (a round trip is dominated). Egg limits hold (CA p.2).

### P37. Black-Necked Grebe's "food cost of 3" (§PR-6.7)
- The printed icons, [wild] included, a "/" cost counting 1
  (`score::food_cost_count`).

### P38. Black-and-White Warbler / Piping Plover take a die from inside or
outside the feeder (US p.1, CA p.2); it stays outside (as RULES-ASIA §AS-3.1).

### P39. Varied Thrush caches [inv] (see P7).

### P40. European Serin discards every food token (B:European Serin
20251108a); [nectar] goes to the spent-nectar space of its habitat.

### P41. Manx Shearwater / Pinktail count themselves (printed "including
this one").

### P42. Willow Warbler: the other player with the most forest cubes (E2).

### P43. Offers for promo pinks (§PR-4.1)
- Offered (not automatic) where declining can matter to others: Grackle,
  Scrub-Jay, Laughing Gull, Weka, Ovenbird, Eurasian Wren, Merlin, Indian
  Courser, and Blue Tit / Song Thrush / Skylark / Broadbill while another
  player's same pink is unused.

### P44. Eastern Whip-Poor-Will
- "Discard 2 [wild] to keep both" is a Yes beside the keeps, offered with 2
  food; the food may come from Ivory Gull (a power cost).
- **Fixed (review W1)**: [nectar] spent on it goes to the spent-nectar space
  of the row the bird was played in (O4: WHEN PLAYED powers use the played
  row; `XFrame::WhipKeep::h`), not always the forest. (Today the bird lives
  only in the forest, so no game changes; the frame now carries the row.)

### P45. Taiwan Blue-Magpie (§PR-6.3)
- Exactly one of the 2 dice is cached: the first may be (Yes/No); if it is
  not, the second must be. The choice on the first die is made before the
  second is taken.

### P46. WHEN PLAYED promo powers that affect other players are offered (review D1)
- Q11: offer a decline wherever using a power can affect others; precedents
  E18 (European Goldfinch's tucks shrink the deck), O28 (Masked Lapwing's
  reset, Welcome Swallow's deck tucks: always offered), M18/P26 (drafts).
- Now offered (`OfferWhite`; a Rose-Ringed Parakeet copy runs at once, its
  pick having offered the decline):
  - Manx Shearwater (the only white "tuck N from the deck" of the packs;
    Sand Martin is teal, Common Murre / Pinktail yellow, unchanged): the deck
    shrinks and tucks behind a flocking bird open Merlin. Not offered when
    N is 0.
  - Pyrrhuloxia: it resets the shared feeder.
  - Dartford Warbler, Meadow Pipit: every player lays eggs (each player's
    eggs are still declinable when they can hurt, E17).
  - Lesser Prairie-Chicken: a bonus card every player scores.
  - Western Capercaillie: a bonus card given to another player.
  - Black Robin: every player passes a bonus card.
  - Eurasian Siskin: every other player is offered a food-for-eggs trade,
    and the owner's deck tuck shrinks the deck.
- Options: (a) automatic, as before; (b) offered. Chosen (b), for
  consistency with E18/O28 and Q11. Each "no" is never forced on others.

### P47. Stale private knowledge of bird cards (review W2)
- `Player::seen` records cards a player knows the place of. It was never
  pruned after setup, so a card once known (a known top-of-deck card, a card
  given or drawn for a choice) stayed "known" after it moved somewhere its
  old knower cannot follow, and `determinize` / `view` kept it in place.
- Fixed: a card that becomes public (discarded face up) leaves every
  `seen` (`discard_push`), so a reshuffled card is hidden from everyone; a
  card moved to a new hidden place by a private choice is known only to the
  chooser (and receiver): tucks from hand (`tuck_from_hand`, [rodent] paid
  with cards), Audouin's Gull / promo look-and-tuck, Asia's drawn cards kept,
  tucked or given, a hand card given (Asia), Yellow Warbler's gift, cards put
  back on top of the deck (`know_only`). A known top card pushed below the
  6 tracked ones by a 7th put-back is forgotten by everyone (`put_on_top`).
- Kept as before (the knowledge is real): a single drawn card kept or tucked
  (the tuck count shows which), a single drawn card given (Oceania).

### P48. Alpine Swift and "action types used this round" (review D2)
- The Swift's cube moves from "play a bird" to its habitat (`cubes_on`).
  Question: does Common Snipe (and the Yellowhammer family, Black-Naped
  Oriole, Gray Wagtail) still count "play a bird" as used?
- Options: (a) count where the cubes ended (as now); (b) track the action
  types used separately from the cubes.
- Chosen (a), no change: B:Lineated Woodpecker 20260510 rules that powers
  checking which action types you used this round "look at where each action
  cube ended up, as that is the game's way of remembering", and that a cube
  moved with a bird changes the action it records. The Swift's printed power
  places the cube in the habitat the same way.

### P49. Great Eared Nightjar's beak (review D5; noted, not modelled)
- The Asian Avians sheet shows its beak as "left and neither"; the engine
  encodes Left only (from the card data). No bonus card or power in the
  engine distinguishes "neither" from a direction for this bird today, so no
  score changes. Revisit if a beak-direction card that counts "neither" is
  added.
