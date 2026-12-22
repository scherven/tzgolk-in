# FDN audit — chunk 1 findings

No suspected misparses in this chunk. Every Oracle clause was compared with its parsed program, and nothing was found at high, medium or low confidence.

Shapes that look odd but were checked against the engine, AST or tests and play correctly:

- Celestial Armor (rare): ETB `Attach` has `"attachment":{"type":"ParentTarget"}` at the root of the trigger. engine/src/game/effects/attach.rs `resolve_attachment_ids` resolves a ParentTarget attachment from the trigger's entering object (the Equipment), so it is correct.
- Chandra, Flameshaper (mythic): +2 `ChooseFromZone` → `GrantCastingPermission` on `TrackedSet`. The "Choose one" narrowing of the tracked set is covered by engine/tests/integration/std_longtail_e.rs.
- Arbiter of Woe (uncommon): "You draw a card and gain 2 life" is nested under the opponent-scoped LoseLife. The draw stays on the printed controller (the CountScope Controller and ScopedPlayer split), and the card has integration tests. With 2 players the result is the same either way.
- Authority of the Consuls (rare): the enters-tapped replacement uses `SetTapState target SelfRef`. This is the same shape as self "enters tapped", and it acts on the replaced, entering object. The card has integration tests.
- Bite Down (common): `Power scope Target` / `damage_source Target` with two targets is covered by the GitHub #4234 test (ambuscade_one_sided_fight_anaphoric.rs).
- Burst Lightning (common): the kicked 4 damage is a sub-ability with condition `AdditionalCostPaidInstead`. This is the engine's built-in "instead" replacement, so damage is not added twice.
- Bloodthirsty Conqueror / Armasaur Guide: the player-event `valid_target` is `Typed{controller:Opponent/You}`. This is the usual player-filter encoding.
- Cat Collector (uncommon): `OncePerTurn` + `DuringPlayersTurn(Controller)` matches "first time during each of your turns".

Checked 57 cards: Abrade; Abyssal Harvester; Adventuring Gear; Aegis Turtle; Aetherize; Affectionate Indrik; Ajani's Pridemate; Ajani, Caller of the Pride; Akroma's Memorial; Alesha, Who Laughs at Fate; Ambush Wolf; An Offer You Can't Refuse; Angel of Finality; Anthem of Champions; Apothecary Stomper; Arahbo, the First Fang; Arbiter of Woe; Arcane Epiphany; Archmage of Runes; Armasaur Guide; Ashroot Animist; Authority of the Consuls; Axgard Cavalry; Bake into a Pie; Balmor, Battlemage Captain; Banishing Light; Banner of Kinship; Battlesong Berserker; Beast-Kin Ranger; Bigfin Bouncer; Billowing Shriekmass; Bite Down; Blanchwood Armor; Blasphemous Edict; Bloodfell Caves; Bloodthirsty Conqueror; Bloom Tender; Blossoming Sands; Boltwave; Brass's Bounty; Brazen Scourge; Brineborn Cutthroat; Broken Wings; Bulk Up; Burglar Rat; Burnished Hart; Burst Lightning; Bushwhack; Cackling Prowler; Campus Guide; Cat Collector; Cathar Commando; Celestial Armor; Cephalid Inkmage; Chandra, Flameshaper; Claws Out; Clinquant Skymage
