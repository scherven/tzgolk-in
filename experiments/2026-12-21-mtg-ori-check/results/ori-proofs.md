# ORI: the parse fragment behind each flagged card (from the session report, 2026-12-21 20:08 local)

Source: `card-data.json` of our phase base `996879e` (Dec 16). Copied from the assistant's report in transcript 4a81ad7f at 2026-12-22 01:08 UTC.

| # | Card | Verdict | Fragment |
|--:|---|---|---|
| 1 | Chandra's Fury (C) | broken: 1 damage hits every creature | `"DamageAll","amount":1,"target":{"type_filters":["Creature"]}` |
| 2 | Dark Dabbling (C) | broken: regenerates one target, not each other creature | `"Regenerate","target":{…"controller":"You","properties":["Another"]}` |
| 3 | Enshrouding Mist (C) | broken: always untaps, renowned condition gone | `"SetTapState","target":"ParentTarget","state":"Untap"` |
| 4 | Nissa's Pilgrimage (C) | broken: spell mastery unimplemented | `"Unimplemented","name":"instead_override"` |
| 5 | Send to Sleep (C) | broken: lasts until *your* next untap | `"UntilNextStepOf":{"step":"Untap","player":"Controller"}` |
| 6 | Suppression Bonds (C) | broken: no Enchant restriction | `static_abilities: [CantAttackOrBlock, CantBeActivated]` |
| 7 | Touch of Moonglove (C) | broken: trigger Unknown | `"mode":{"Unknown":"a creature dealt damage by that creature dies"}` |
| 8 | Vine Snare (C) | broken: single recipient | `"PreventDamage","recipient_scope":"Single","scope":"CombatDamage"` |
| 9 | Goblin Glory Chaser (U) | broken: renowned condition unrecognised | `"AddKeyword":"Menace","condition":{"type":"Unrecognized"}` |
| 10 | Joraga Invocation (U) | **likely false alarm** | `"MustBeBlocked"… "duration":"UntilEndOfTurn"` |
| 11 | Necromantic Summons (U) | broken: +2 counters unimplemented | `"Unimplemented","name":"unrecognized_clause_head"` |
| 12 | Prism Ring (U) | broken: no colour filter | `"mode":"SpellCast","execute":"GainLife 1"` |
| 13 | Sentinel of the Eternal Watch (U) | **likely false alarm** | `"controller":"ScopedPlayer","constraint":"OnlyDuringOpponentsTurn"` |
| 14 | Swift Reckoning (U) | broken (worst): Destroy hangs under spell mastery | `"CastFromZone","sub_ability":{"Destroy"…},"condition":"instants/sorceries in graveyard ≥ 2"` |
| 15 | Alhammarret (R) | broken: name choice unimplemented | `"Unimplemented","name":"unknown"` |
| 16 | Gaea's Revenge (R) | broken: targeting protection unparsed | `"mode":{"Other":"~ can't be the target of nongreen…"}` |
| 17 | Gilt-Leaf Winnower (R) | broken: P≠T check missing | `"Destroy","target":{…{"Non":"Elf"}}` |
| 18 | Honored Hierarch (R) | broken: renowned condition unrecognised | `"condition":{"type":"Unrecognized","text":"~ is renowned"}` |
| 19 | Infinite Obliteration (R) | broken: any card name | `"Choose","choice_type":"CardName"` |
| 20 | Kothophed (R) | broken: trigger Unknown | `"mode":{"Unknown":"Whenever a permanent owned by another player…"}` |
| 21 | Talent of the Telepath (R) | broken: spell mastery unimplemented | `"max_casts":1`, `"Unimplemented","name":"instead_override"` |
| 22 | Chandra, Fire of Kaladesh (M) | broken: exiles the pinged target, never transforms | `"DealDamage 1" → ChangeZone Exile ParentTarget` |
| 23 | Chandra, Roaring Flame −7 (M) | broken: no emblem | `DamageEachPlayer 6 → DealDamage 3 player_scope All` |
| 24 | Erebos's Titan (M) | broken: trigger Unknown | `"mode":{"Unknown":"Whenever a creature card leaves an opponent's graveyard"}` |
| 25 | Jace, Telepath Unbound −3 (M) | broken: card exiled before it can be cast | `CastFromZone → ChangeZone Exile ParentTarget` |
| 26 | Gideon, Battle-Forged +2 (M) | broken: forced attack unimplemented | `"Unimplemented","name":"unparsed_verb_arguments"` |
| 27 | Nissa, Sage Animist −7 (M) | broken: Nissa becomes a land | `{"affected":"SelfRef","modifications":[{"AddType":"Land"}]}` |

Net: 24 of 26 cards (25 faces) really broken; 2 likely false alarms.
