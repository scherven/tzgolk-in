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
