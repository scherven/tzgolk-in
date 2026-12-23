# Writer b: branch tzgolk/cards-b, folder mtg/phase-wt.nosync/cards-b

Everything is committed on the branch. A card counts as fixed only when its hand-over says `accepted`.
Read the tester's answers with `python3.12 mtg/tools/card_tester.py reports b`.

| Set | Fixed (accepted) | Handed over, no answer yet | False alarms | Still open |
|---|---|---|---|---|
| SOS | 0 | 20 | 9 | 1 |
| TMT | 0 | 8 flagged, plus 5 unflagged TMT and older cards | 3 | 5 |
| ECL (17 flagged) | 0 | 9 flagged, plus 7 unflagged ECL and older cards | 7 | 2 (one of them never flagged) |
| SPM (20 flagged) | 0 | 14 flagged, plus Spider-Man Noir and about 15 older cards | 1 | 5 |

## SOS hand-overs
- b-001: Page, Loose Leaf (all Grandeur cards: a comma inside the discarded card's name)
- b-002: Follow the Lumarets; Ennis, Debate Moderator. False alarms: Borrowed Knowledge, Muse Seeker, Paradox Surveyor, Stress Dream
- b-003: Magmablood Archaic; Mana Sculpt (also Mana Drain, Scattering Stroke, Plasm Capture). Also carries a fix to b-002's Ennis test
- b-004: Moment of Reckoning; Steal the Show
- b-005: Deflecting Palm (also New Way Forward, Auriok Replica, Burrenton Forge-Tender, Consulate Surveillance, Healing Grace, Shieldmage Advocate, all Circles of Protection). False alarms: The Dawning Archaic, Efreet Flamepainter
- b-006: Dina's Guidance; Choreographed Sparks; Berserk (also Dark Tutor, Nalfeshnee, Norritt, Nettling Imp, Angrath the Flame-Chained)
- b-007: detector exceptions and tests for false alarms Suspend Aggression, Ral Zarek Guest Lecturer, Bind to Life, Fetch Quest

## SOS open
- Petrified Hamlet: "choose a LAND card name" loses "land". Shared with about 14 older cards (Meddling Mage, Nevermore, Phyrexian Revoker ...). Needs a characteristic on ChoiceType::CardName plus a name-to-types lookup when the answer is checked, the AI's candidates and the client. Left: mid-size, small effect on play.
- All unflagged SOS cards read (362 faces): no further gap found. Known engine-wide simplification, not touched: "for the first time each turn" is a once-per-turn limit, so a permanent that arrives after the first event still triggers (Leech Collector).
- Older cards left flagged on the way: Refraction Trap, Mourner's Shield, Protective Sphere (color qualifiers on the chosen source); Illuna / Ketria ("onto the battlefield or into your hand"); Free the Fae.

## TMT hand-overs (nothing on this branch has been compiled yet)
- b-008: Shark Shredder, The Ooze, Courier of Comestibles, Michelangelo Improviser, North Wind Avatar, Pizza Face, Tawnos's Tinkering, Bebop & Rocksteady, and older cards with the same cause (Ink-Eyes, Skullsnatcher, Scion of Darkness, Zareth San, Zombie Cannibal, Fire Lord Sozin, Fire Nation Salvagers, Cleopatra, Koya, Death Wish, Mastermind's Acquisition, Trouble in Pairs, Stranglehold). False alarms: Karai, Turtle Van, Krang Master Mind
- b-009 (not flagged, found by reading): Everything Pizza, Brilliance Unleashed, Lyzolda the Blood Witch Avatar
- b-010 (not flagged, found by reading): "them" after a mass effect did nothing: Broadcast Takeover, Dihada, Mutinous Massacre, Rowan Fearless Sparkmage, Tibalt the Fiend-Blooded, Mob Rule (own creatures were missed), Insurrection, Take the Bait, Out of Time (its time-counter count is not tested), Guul Draz Overseer, Marsh Casualties, Dauntless Unity, Pride of Conquerors

## TMT open
- Mikey & Don: "enters with an additional +1/+1 counter" on a cast-from-library permission. Needs a counter field on PendingEntersModifications (~35 struct literals); safer once a compiler answer is quick.
- Ninja Teen: sneak costs from the graveyard need a new cast permission.
- Turtles Forever: search the library and/or outside the game. Plague of Vermin: repeat until nobody pays life.
- All Will Be One: the player-counter event does not say who put the counters, so counters on players are missed.
- Yuna's Decision (not TMT): one card of each kind behind an "if you do".
- All unflagged TMT cards read: no further gap found.

## ECL hand-overs
- b-011: Deepway Navigator, Shadow Urchin, Mirrormind Crown, Goliath Daydreamer (also Gandalf of the Secret Fire, Dragon-Kami's Egg), Lluwen, Tam (also Earnest Fellowship). False alarms with tests: Stalactite Dagger, Temporal Cleansing, Gathering Stone, Perfect Intimidation, Pyrrhic Strike, End-Blaze Epiphany, Flitterwing Nuisance

- b-012 (not flagged, found by reading): Dawn-Blessed Pennant, Eclipsed Realms, Echoing Cavern
- b-013: Spinerock Tyrant, Sanar Innovative First-Year; same cause: Spider-Verse, Mizzix Replica Rider

## ECL open
- Spry and Mighty: choose exactly two creatures without targeting, X = the difference of their powers. Left: needs a new "chosen pair" quantity for one rare.
- Mistbind Clique (reprint slot): the "is championed" trigger is never fired by the engine. Left: a new event for one card.
- Glimmervoid Basin (a plane) shares Spinerock's wording; not touched.
- All unflagged ECL cards read (about 290 faces): no further gap found.

## SPM hand-overs
- b-014: Unstable Experiment, Scarlet Spider, Shadow of the Goblin, Oscorp Industries, Spider-Punk, Ultimate Spider-Man, Hydro-Man, Mysterio, Gwenom, Behold the Sinister Six!, Mister Negative, Mindbreak Trap, Tangle (older: The Belligerent, Disciple of Kangee, Drover of the Swine, Long Rest, Ertai's Scorn). Spider-Verse is in b-013. False alarms: The Spot, Arachne, Lizard, Black Cat, Terrific Team-Up. b-014 alone does not compile (an import in oracle_effect/lower.rs); b-015 has it.
- b-015 (not flagged in SPM, found by reading): Spider-Man Noir, The Death of Gwen Stacy; same causes: the five Ordeals, Thraben Charm, Stonespeaker Crystal

## SPM open
- Kraven the Hunter: "greatest power among creatures that player controls" must compare with the creature that just left. No such look-back comparison exists.
- The Clone Saga III: not checked whether the chosen name survives the Saga's sacrifice.
- Stangg's second sentence still sacrifices at once; Phantasmal Form and Xathrid Gorgon still lose the color.
- All unflagged SPM cards read: no further gap found.
