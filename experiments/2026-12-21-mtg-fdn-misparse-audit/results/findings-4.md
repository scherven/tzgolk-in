# FDN audit, chunk 4: findings

- **Secluded Courtyard** (uncommon)
  - Oracle: "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type **or activate an ability of a creature source of the chosen type**."
  - JSON: `"restrictions":["ChosenCreatureType"]`
  - In play: `ManaSpendRestriction::ChosenCreatureType` becomes `ManaRestriction::OnlyForCreatureType` (engine/src/game/effects/mana.rs:743). `ManaRestriction::allows_activation` returns `false` for that variant (phase-ast/src/types/mana.rs:976). So the coloured mana can't pay for activated abilities of creatures of the chosen type. The parse drops the ability half of the OR. A variant that would fit is `SpellTypeOrAbilityActivation` with the chosen type. Small impact in Limited.
  - Confidence: medium. The parse is clearly incomplete; it matters only when you activate a creature ability with this mana.

## Checked and not flagged (notes)
- Slumbering Cerberus: the `CantUntap` static gates only the untap step. Process-one-untap doesn't consult it (engine/src/game/effects/tap_untap.rs:1823), so the Morbid untap trigger still works.
- Ravenous Amulet and Nine-Lives Familiar: `CountersOn{scope:Source}` falls back to the source incarnation or last known information (`read_counters_on_scope`, engine/src/game/quantity.rs:9578). The count after a sacrifice or death is therefore right. The bare `CastFromZone` condition (no zone) is documented as "if you cast it" for Nine-Lives Familiar.
- Omniscience: `affected: Any` is fine. `cast_free_permission_from_source` requires the source's controller to be the caster.
- Scrawling Crawler: `Draw target Controller` together with `player_scope All` is fine, because the scope rebinds the controller for each player.
- Perforating Artist: the unless-cost "OneOf sacrifice nonland permanent or discard" with payer ScopedPlayer is a pattern the engine already tests (simultaneous_unless.rs).
- Mild-Mannered Librarian: `RemoveAllSubtypes` + Werewolf matches "becomes a Werewolf" (it replaces the creature types).

Checked 57 cards: Micromancer, Midnight Snack, Mild-Mannered Librarian, Mischievous Mystic, Mischievous Pup, Mocking Sprite, Mossborn Hydra, Muldrotha, the Gravetide, Needletooth Pack, Nessian Hornbeetle, Nine-Lives Familiar, Niv-Mizzet, Visionary, Omniscience, Overrun, Painful Quandary, Paradise Druid, Perforating Artist, Phyrexian Arena, Pilfer, Preposterous Proportions, Prideful Parent, Progenitus, Quakestrider Ceratops, Quick-Draw Katana, Quilled Greatwurm, Raise the Past, Ravenous Amulet, Reassembling Skeleton, Reclamation Sage, Refute, Resolute Reinforcements, Revenge of the Rats, Rise of the Dark Realms, Rite of the Dragoncaller, Rogue's Passage, Ruby, Daring Tracker, Rugged Highlands, Run Away Together, Rune-Scarred Demon, Rune-Sealed Wall, Sanguine Syphoner, Savannah Lions, Scavenging Ooze, Scoured Barrens, Scrawling Crawler, Searslicer Goblin, Secluded Courtyard, Seeker's Folly, Seismic Rupture, Self-Reflection, Serra Angel, Shivan Dragon, Sire of Seven Deaths, Skyknight Squire, Skyship Buccaneer, Slagstorm, Slumbering Cerberus
