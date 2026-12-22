# FDN audit — chunk 3 findings

No suspected misparses found in this chunk. Every Oracle clause matched its parsed program on targets, filters, amounts, durations, conditions, optionality, trigger events and costs.

Cases that looked odd at first, and how each was resolved (none is a bug):

- Grow from the Ashes (common): the kicked branch is a nested SearchLibrary(2) with `condition: AdditionalCostPaidInstead` and an `else_ability`. This is the parser's deliberate FoldSearchIntoElse pattern (phase-parser oracle_effect/mod.rs ~61501). The engine's instead-override swap handles it (engine effects/mod.rs `is_instead_override` / `instead_declined_continuation`). Plays correctly.
- Liliana, Dreadhorde General (mythic), −9: `ChooseAndSacrificeRest` with `chooser_scope: EachPlayerSelf` and an unrestricted Permanent filter. effects/choose_and_sacrifice_rest.rs:76-87 limits the players to the ability's `player_scope` (Opponent). Correct.
- Lathril, Blade of the Elves (rare): the ability has `player_scope: Opponent`, and its GainLife sub has no target. That sub is not a scoped-local continuation, so it detaches and runs once for the controller. Correct.
- Hare Apparent (common): `Named "hare apparent"` is lowercase, but name matching is case-insensitive (`card_names_match`, filter.rs:14347).
- Koma, World-Eater (rare): `CantBeCountered` has no active_zones. It is a self-referential prohibition, and functioning_abilities.rs:243 makes those work on the stack.
- Goblin Bushwhacker and Heraldic Banner: a bare `AddToughness` without a value means +0, which matches "+1/+0".

Checked 57 cards: Gleaming Barrier, Gnarlid Colony, Goblin Boarders, Goblin Bushwhacker, Goblin Negotiation, Goblin Surprise, Goldvein Pick, Good-Fortune Unicorn, Gorehorn Raider, Grappling Kraken, Grim Tutor, Grow from the Ashes, Guarded Heir, Gutless Plunderer, Hare Apparent, Healer's Hawk, Heartfire Immolator, Helpful Hunter, Herald of Eternal Dawn, Heraldic Banner, Hero's Downfall, Heroic Reinforcements, Hidetsugu's Second Rite, High Fae Trickster, High-Society Hunter, Homunculus Horde, Hungry Ghoul, Icewind Elemental, Imprisoned in the Moon, Incinerating Blast, Infernal Vessel, Infestation Sage, Inspiration from Beyond, Inspiring Call, Inspiring Paladin, Involuntary Employment, Joust Through, Juggernaut, Jungle Hollow, Kaito,  Cunning Infiltrator, Kellan,  Planar Trailblazer, Kiora,  the Rising Tide, Koma,  World-Eater, Krenko,  Mob Boss, Kykar,  Zephyr Awakener, Lathril,  Blade of the Elves, Leyline Axe, Lightshell Duo, Liliana,  Dreadhorde General, Llanowar Elves, Loot,  Exuberant Explorer, Luminous Rebuke, Lunar Insight, Macabre Waltz, Make Your Move, Marauding Blight-Priest, Meteor Golem
