# Unsupported cards in the first five sets (M10, KTK, ISD, ROE, RTR)

From phase's coverage report at commit cd94384 (2026-12-16). Only cards in normal pack sheets are listed; basic lands are left out. Reasons are phase's own diagnosis. A card missing from this list has parsed cleanly, which does not prove it plays correctly: the stage-0 audit checks that.

| Set | Unsupported | C | U | R | M |
|---|--:|--:|--:|--:|--:|
| M10 | 11 / 229 | 0 | 0 | 5 | 6 |
| KTK | 22 / 249 | 7 | 5 | 8 | 2 |
| ISD | 23 / 249 | 6 | 4 | 10 | 3 |
| ROE | 13 / 228 | 4 | 2 | 4 | 3 |
| RTR | 22 / 249 | 1 | 7 | 10 | 4 |

### M10 — Magic 2010: 11 of 229 unsupported

| Rarity | Card | What phase gets wrong |
|---|---|---|
| rare | Capricious Efreet | misparse: missing_effect — "At the beginning of your upkeep, choose target nonland permanent you control and up to two target nonland perm"<br>ParseWarning:target-fallback — "[warning:target-fallback] choose-target phrase continues past the parsed target 'and up to two target nonland " |
| rare | Haunting Echoes | misparse: dropped_qualifier — "Exile all cards from target player's graveyard other than basic land cards. / For each card exiled this way, s" |
| rare | Hive Mind | misparse: target_wrong — "Each of those players may choose new targets for their copy." |
| rare | Mirror of Fate | unparsed_verb_arguments — "{T}, Sacrifice ~: Choose up to seven face-up exiled cards you own. Exile all the cards from your library, then" |
| rare | Warp World | unparsed_verb_arguments — "reveal that many cards from the top of their library" |
| mythic | Ajani Goldmane | unparsed_verb_arguments — "[−6]: Create a white Avatar creature token. It has "~'s power and toughness are each equal to your life total." |
| mythic | Chandra Nalaar | Swallow:DamageSubjectConjunction — "[−8]: Chandra Nalaar deals 10 damage to target player or planeswalker and each creature that player or that pl" |
| mythic | Darksteel Colossus | misparse: wrong_player — "If Darksteel Colossus would be put into a graveyard from anywhere, reveal Darksteel Colossus and shuffle it in" |
| mythic | Master of the Wild Hunt | ResolverFeature:structural:shared_shield_split_unoffered — "Not handled by the engine (structural): shared_shield_split_unoffered" |
| mythic | Protean Hydra | misparse: wrong_count — "Whenever a +1/+1 counter is removed from this creature, put two +1/+1 counters on it at the beginning of the n" |
| mythic | Sphinx Ambassador | Swallow:Condition_If — "Whenever this creature deals combat damage to a player, search that player's library for a card, then that pla" |

### KTK — Khans of Tarkir: 22 of 249 unsupported

| Rarity | Card | What phase gets wrong |
|---|---|---|
| common | Arrow Storm | instead_override — "Raid — If you attacked this turn, instead ~ deals 5 damage to that permanent or player and the damage can't be"<br>misparse: missing_effect — "Raid — If you attacked this turn, instead Arrow Storm deals 5 damage to that permanent or player and the damag" |
| common | Barrage of Boulders | misparse: condition_wrong — "Barrage of Boulders deals 1 damage to each creature you don't control. / Ferocious — If you control a creature" |
| common | Bring Low | target_has_unknown_keyword_condition — "If that creature has a +1/+1 counter on it, ~ deals 5 damage to it instead" |
| common | Embodiment of Spring | misparse: wrong_object — "Search your library for a basic land card, put it onto the battlefield tapped, then shuffle." |
| common | Lens of Clarity | misparse: missing_effect — "You may look at the top card of your library and at face-down creatures you don't control any time." |
| common | Savage Punch | Swallow:Duration_UntilEndOfTurn — "Ferocious — The creature you control gets +2/+2 until end of turn before it fights if you control a creature w" |
| common | Smoke Teller | unparsed_verb_arguments — "{1}{U}: Look at target face-down creature." |
| uncommon | Burn Away | misparse: wrong_object — "When that creature dies this turn, exile its controller's graveyard." |
| uncommon | Dragon Grip | misparse: missing_effect — "Ferocious — If you control a creature with power 4 or greater, you may cast this spell as though it had flash." |
| uncommon | Jeskai Charm | misparse: target_wrong — "Jeskai Charm deals 4 damage to target opponent or planeswalker." |
| uncommon | Quiet Contemplation | misparse: wrong_duration — "If you do, tap target creature an opponent controls and it doesn't untap during its controller's next untap st" |
| uncommon | Stubborn Denial | misparse: wrong_object — "Ferocious — If you control a creature with power 4 or greater, counter that spell instead." |
| rare | Crackling Doom | misparse: wrong_player — "Each opponent sacrifices a creature with the greatest power among creatures that player controls." |
| rare | Deflecting Palm | misparse: wrong_duration — "The next time a source of your choice would deal damage to you this turn, prevent that damage." |
| rare | Ghostfire Blade | static_structure — "~'s equip ability costs {2} less to activate if it targets a colorless creature." |
| rare | Icy Blast | misparse: wrong_duration — "Ferocious — If you control a creature with power 4 or greater, those creatures don't untap during their contro" |
| rare | Kheru Lich Lord | misparse: wrong_object — "Exile that card at the beginning of your next end step. / If it would leave the battlefield, exile it instead " |
| rare | Kheru Spellsnatcher | misparse: wrong_zone — "If that spell is countered this way, exile it instead of putting it into its owner's graveyard. / You may cast" |
| rare | Rakshasa Vizier | misparse: dropped_qualifier — "Whenever one or more cards are put into exile from your graveyard, put that many +1/+1 counters on this creatu" |
| rare | Trail of Mystery | unparsed_verb_arguments — "if it's a creature, it gets +2/+2 until end of turn" |
| mythic | Anafenza, the Foremost | misparse: dropped_qualifier — "If a nontoken creature an opponent owns would die or a creature card not on the battlefield would be put into " |
| mythic | See the Unwritten | instead_override — "Ferocious — If you control a creature with power 4 or greater, you may put two creature cards onto the battlef" |

### ISD — Innistrad: 23 of 249 unsupported

| Rarity | Card | What phase gets wrong |
|---|---|---|
| common | Blazing Torch | granter_reference_unreached — "Equipped creature has "{T}, Sacrifice Blazing Torch: ~ deals 2 damage to any target."" |
| common | Bonds of Faith | Static:Unrecognized(it's a Human. Otherwise, it can't attack or block) — "Enchanted creature gets +2/+2 as long as it's a Human. Otherwise, it can't attack or block." |
| common | Caravan Vigil | instead_override — "Morbid — You may put that card onto the battlefield instead of putting it into your hand if a creature died th" |
| common | Curse of the Pierced Heart | misparse: wrong_player — "At the beginning of enchanted player's upkeep, this Aura deals 1 damage to that player or a planeswalker that " |
| common | Moonmist | misparse: dropped_qualifier — "Prevent all combat damage that would be dealt this turn by creatures other than Werewolves and Wolves." |
| common | Spare from Evil | ResolverFeature:structural:inert_protection_quality_grant — "Not handled by the engine (structural): inert_protection_quality_grant" |
| uncommon | Cellar Door | misparse: wrong_object — "{3}, {T}: Target player puts the bottom card of their library into their graveyard." |
| uncommon | Make a Wish | misparse: wrong_count — "Return two cards at random from your graveyard to your hand." |
| uncommon | Runic Repetition | misparse: target_wrong — "Return target exiled card with flashback you own to your hand." |
| uncommon | Trepanation Blade | misparse: wrong_zone — "Whenever equipped creature attacks, defending player reveals cards from the top of their library until they re" |
| rare | Back from the Brink | misparse: cost_wrong — "Exile a creature card from your graveyard and pay its mana cost:" |
| rare | Creeping Renaissance | unparsed_verb_arguments — "Choose a permanent type. Return all cards of the chosen type from your graveyard to your hand." |
| rare | Dearly Departed | as_long_as_gate — "As long as ~ is in your graveyard, each Human creature you control enters with an additional +1/+1 counter on " |
| rare | Divine Reckoning | misparse: wrong_object — "Destroy the rest." |
| rare | Heretic's Punishment | unparsed_quantity — "deal damage to that permanent or player equal to the greatest mana value among the milled cards" |
| rare | Manor Gargoyle | Static:Unrecognized(it has defender) — "This creature has indestructible as long as it has defender." |
| rare | Mindshrieker | misparse: wrong_object — "This creature gets +X/+X until end of turn, where X is the milled card's mana value." |
| rare | Moldgraf Monstrosity | misparse: wrong_count — "When this creature dies, exile it, then return two creature cards at random from your graveyard to the battlef" |
| rare | Nevermore | misparse: dropped_qualifier — "As this enchantment enters, choose a nonland card name." |
| rare | Undead Alchemist | misparse: missing_effect — "If a Zombie you control would deal combat damage to a player, instead that player mills that many cards." |
| mythic | Essence of the Wild | static_structure — "Creatures you control enter as a copy of ~." |
| mythic | Garruk Relentless // Garruk, the Veil-Cursed | Trigger:When Garruk has two or fewer loyalty counters on him — "When Garruk has two or fewer loyalty counters on him, transform him." |
| mythic | Liliana of the Veil | unrecognized_clause_head — "[−6]: Separate all permanents target player controls into two piles. That player sacrifices all permanents in " |

### ROE — Rise of the Eldrazi: 13 of 228 unsupported

| Rarity | Card | What phase gets wrong |
|---|---|---|
| common | Brood Birthing | misparse: missing_effect — "If you control an Eldrazi Spawn, create three 0/1 colorless Eldrazi Spawn creature tokens. / They have "Sacrif" |
| common | Narcolepsy | misparse: wrong_object — "At the beginning of each upkeep, if enchanted creature is untapped, tap it." |
| common | Perish the Thought | misparse: wrong_player — "That player shuffles that card into their library." |
| common | Venerated Teacher | put_counter_tail — "put two level counters on each creature you control with level up" |
| uncommon | Curse of Wizardry | misparse: dropped_qualifier — "Whenever a player casts a spell of the chosen color, that player loses 1 life." |
| uncommon | Warmonger's Chariot | misparse: wrong_object — "As long as equipped creature has defender, it can attack as though it didn't have defender." |
| rare | Dormant Gomazoa | Trigger:Whenever you become the target of a spell — "Whenever you become the target of a spell, you may untap ~." |
| rare | Hedron-Field Purists | misparse: condition_wrong — "LEVEL 1-4 1/4 If a source would deal damage to you or a creature you control, prevent 1 of that damage. / LEVE" |
| rare | Lightmine Field | misparse: trigger_wrong — "Whenever one or more creatures attack" |
| rare | Spawnsire of Ulamog | misparse: dropped_qualifier — "{20}: Cast any number of Eldrazi spells from among cards you own outside the game without paying their mana co" |
| mythic | Cast Through Time | misparse: wrong_player — "Instant and sorcery spells you control have rebound." |
| mythic | Emrakul, the Aeons Torn | ResolverFeature:structural:inert_protection_quality_grant — "Not handled by the engine (structural): inert_protection_quality_grant" |
| mythic | Sarkhan the Mad | ResolverFeature:structural:shared_shield_split_unoffered — "Not handled by the engine (structural): shared_shield_split_unoffered" |

### RTR — Return to Ravnica: 22 of 249 unsupported

| Rarity | Card | What phase gets wrong |
|---|---|---|
| common | Annihilating Fire | misparse: dropped_qualifier — "If a creature dealt damage this way would die this turn, exile it instead." |
| uncommon | Dryad Militant | misparse: wrong_object — "If an instant or sorcery card would be put into a graveyard from anywhere, exile it instead." |
| uncommon | Izzet Staticaster | unparsed_verb_arguments — "{T}: ~ deals 1 damage to target creature and each other creature with the same name as that creature."<br>misparse: missing_effect — "{T}: This creature deals 1 damage to target creature and each other creature with the same name as that creatu" |
| uncommon | Rakdos Charm | ResolverFeature:structural:shared_shield_split_unoffered — "Not handled by the engine (structural): shared_shield_split_unoffered" |
| uncommon | Rix Maadi Guildmage | Swallow:Duration_ThisTurn — "{B}{R}: Target player who lost life this turn loses 1 life." |
| uncommon | Soul Tithe | SilentDrop:1_of_2 — "Enchant nonland permanent" |
| uncommon | Syncopate | misparse: wrong_zone — "If that spell is countered this way, exile it instead of putting it into its owner's graveyard." |
| uncommon | Tablet of the Guilds | unparsed_quantity — "gain 1 life for each of the chosen colors it is" |
| rare | Conjured Currency | unparsed_verb_arguments — "exchange control of ~ and target permanent you neither own nor control" |
| rare | Counterflux | misparse: target_wrong — "Counter target spell you don't control." |
| rare | Death's Presence | misparse: wrong_object — "Whenever a creature you control dies, put X +1/+1 counters on target creature you control, where X is the powe" |
| rare | Firemind's Foresight | unrecognized_clause_head — "repeat this process for instant cards with mana values 2 and 1" |
| rare | Grave Betrayal | misparse: wrong_player — "Whenever a creature you don't control dies, return it to the battlefield under your control with an additional" |
| rare | Guild Feud | unrecognized_clause_head — "You do the same with the top three cards of your library" |
| rare | Nivmagus Elemental | misparse: cost_wrong — "Exile an instant or sorcery spell you control: Put two +1/+1 counters on this creature." |
| rare | Search the City | Trigger:Whenever you play a card with the same name as one of the exiled cards — "Whenever you play a card with the same name as one of the exiled cards, you may put one of those cards with th" |
| rare | Slaughter Games | misparse: dropped_qualifier — "Choose a nonland card name. / Search target opponent's graveyard, hand, and library for any number of cards wi" |
| rare | Sphinx of the Chimes | misparse: cost_wrong — "Discard two nonland cards with the same name" |
| mythic | Angel of Serenity | misparse: wrong_zone — "When this creature enters, you may exile up to three other target creatures from the battlefield and/or creatu" |
| mythic | Jace, Architect of Thought | unrecognized_clause_head — "An opponent separates those cards into two piles"<br>ParseWarning:target-fallback — "[warning:target-fallback] parse_target could not classify 'pile into your hand and the other'"<br>Swallow:DynamicQty — "[−8]: For each player, search that player's library for a nonland card and exile it, then that player shuffles" |
| mythic | Rakdos's Return | misparse: target_wrong — "Rakdos's Return deals X damage to target opponent or planeswalker." |
| mythic | Vraska the Unseen | misparse: trigger_wrong — "[+1]: Until your next turn, whenever a creature deals combat damage to Vraska, destroy that creature." |
