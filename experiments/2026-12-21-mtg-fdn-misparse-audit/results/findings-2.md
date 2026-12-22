# FDN audit — chunk 2 findings

No suspected misparses in this chunk. Every Oracle clause was compared with its parsed program. Where a field looked odd, I checked the type definitions and engine code (or existing phase tests) before deciding:

- Curator of Destinies — `"chooser":{"type":"Controller"}` looks wrong for "An opponent chooses". But `resolve_looked_at_face_down_face_up` (engine/src/game/effects/separate_piles.rs) ignores `chooser` and always has an opponent choose. Not a bug.
- Exsanguinate, Consuming Aberration, Etali — `player_scope` makes each scoped player the acting player. Exsanguinate's gain-equal-to-total is pinned by `life_total_saturation.rs`; Etali by `issue_8431_etali_primal_storm_cast_window.rs`.
- Fishing Pole — "If you do" after a mandatory RemoveCounter uses `OptionalEffectPerformed`. Remove-counter outcome signalling is covered (`counters.rs`, `sun_droplet_remove_counter_infeasible_4776.rs`).
- Drakuseth — the second leg's `{"type":"Typed","properties":[OtherThanEarlierTargets]}` can still target players (`damage_compound_optional_second_target.rs`).
- Elenda — `HexproofFrom CardType "instants"` is normalised (keywords.rs maps "instants" to Instant).
- Embercleave — `"attachment":{"type":"ParentTarget"}` on the ETB attach is pinned by `issue_605_calming_licid.rs`.
- Fiery Annihilation — the "exile it instead" rider is bound to `ParentTargetSlot` index 0 (the creature), pinned by `attached_to_declared_target.rs`.
- Divine Resilience — `AdditionalCostPaidInstead` swaps in the kicked sub, whose `multi_target:{}` means any number of targets (max None).
- Erudite Wizard — Drawn with `valid_target Typed{controller:You}` matches only you (`player_matches_filter_as`). NthDrawThisTurn n=2 is right.
- Fake Your Own Death — the Treasure goes to the controller of the granted trigger, and that is correct: "you" in a granted quoted ability is the creature's controller.

## Side note (not a card bug)
The phase checkout (mtg/phase.nosync) is mid-merge. Several source files contain unresolved conflict markers, for example `crates/engine/src/game/effects/separate_piles.rs` around the `LookedAtFromLibraryTopFaceDownFaceUp` arm, plus oracle_trigger.rs, oracle_effect/mod.rs, quantity.rs and layers.rs. A rebuild of the engine or parser from this tree will fail until the merge is resolved.

Checked 57 cards: Condemn; Consuming Aberration; Courageous Goblin; Crackling Cyclops; Crypt Feaster; Crystal Barricade; Curator of Destinies; Dauntless Veteran; Day of Judgment; Dazzling Angel; Diregraf Ghoul; Dismal Backwater; Divine Resilience; Doubling Season; Dragon Trainer; Drake Hatcher; Drakuseth, Maw of Flames; Dreadwing Scavenger; Dwynen's Elite; Dwynen, Gilt-Leaf Daen; Eager Trufflesnout; Eaten Alive; Electroduplicate; Elementalist Adept; Elenda, Saint of Dusk; Elfsworn Giant; Elvish Archdruid; Elvish Regrower; Embercleave; Empyrean Eagle; Erudite Wizard; Essence Scatter; Etali, Primal Storm; Evolving Wilds; Exemplar of Light; Exsanguinate; Extravagant Replication; Faebloom Trick; Fake Your Own Death; Fanatical Firebrand; Felidar Savior; Felling Blow; Fiend Artisan; Fiendish Panda; Fiery Annihilation; Firebrand Archer; Firespitter Whelp; Fishing Pole; Flamewake Phoenix; Fleeting Distraction; Fleeting Flight; Frenzied Goblin; Garruk's Uprising; Genesis Wave; Ghalta, Primal Hunger; Giada, Font of Hope; Giant Growth
