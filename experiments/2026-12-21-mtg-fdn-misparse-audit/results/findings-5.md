# FDN audit, chunk 5: findings

No high- or medium-confidence misparses found in this chunk. One low-confidence edge case:

- **Vanguard Seraph** [common]
  - Oracle: "Whenever you gain life for the first time each turn, surveil 1."
  - JSON: `"mode":"LifeGained",... "constraint":{"type":"OncePerTurn"}`
  - In play: `OncePerTurn` (spent_by Triggering) means "triggers only once each turn". The card instead means "the first life gain of the turn". These differ only when you already gained life this turn before the Seraph was on the battlefield (or while it was phased out). In that case phase triggers on the next gain and the real card does not. This is rare, and it affects only a surveil 1.
  - Confidence: low

Checked and judged correct, with notes:
- Soul-Shackled Zombie: `player_scope: Opponent` sits on LoseLife with GainLife as its sub. In engine `detach_after_player_scope_local_chain` (crates/engine/src/game/effects/mod.rs), GainLife is not a local continuation, so it detaches and runs once for you, not once per opponent. Correct.
- Tinybones: Discard `target: Controller` + `player_scope: Opponent`. This rebinds to each opponent, matching "Each opponent discards a card".
- Strongbox Raider: ChooseFromZone uses the default candidate source `Legacy`, which reads the tracked set from ExileTop first. So the choice is among the two exiled cards.
- Sure Strike: `{"type":"AddToughness"}` with no value means +0 (the value field is omitted when it's 0).

Checked 53 cards: Snakeskin Veil, Solemn Simulacrum, Soul-Shackled Zombie, Soulstone Sanctuary, Sower of Chaos, Spectral Sailor, Sphinx of Forgotten Lore, Sphinx's Tutelage, Spinner of Souls, Spitfire Lagac, Squad Rallier, Stab, Strix Lookout, Stroke of Midnight, Stromkirk Bloodthief, Strongbox Raider, Sun-Blessed Healer, Sure Strike, Swiftblade Vindicator, Swiftfoot Boots, Swiftwater Cliffs, Sylvan Scavenging, Tatyova Benthic Druid, Temporal Manipulation, Think Twice, Thornwood Falls, Thousand-Year Storm, Thrill of Possibility, Time Stop, Tinybones Bauble Burglar, Tolarian Terror, Tragic Banshee, Tranquil Cove, Treetop Snarespinner, Twinblade Blessing, Twinflame Tyrant, Uncharted Voyage, Valkyrie's Call, Vampire Gourmand, Vampire Nighthawk, Vampire Soulcaller, Vanguard Seraph, Vengeful Bloodwitch, Vivien Reid, Wardens of the Cycle, Wary Thespian, Wildwood Scourge, Wind-Scarred Crag, Witness Protection, Youthful Valkyrie, Zimone Paradox Sculptor, Zombify, Zul Ashur Lich Lord
