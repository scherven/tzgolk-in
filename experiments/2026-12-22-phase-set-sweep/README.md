---
id: 2026-12-22-phase-set-sweep
title: Phase card fixes set by set, newest first: TRK, FRA, HOB, MSH
area: mtg
kind: run
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-phase-merge-and-card-fixes]
---

## Question

Which cards in the four newest draft sets (TRK, FRA, HOB, MSH) does our phase engine play wrong or not at all, and can they be fixed? This is the first stretch of the set-by-set sweep that follows the ORI/FDN/DSK fixes. MBC is skipped (not a draft set).

## Setup

- Branch `tzgolk/fix-sweep` (worktree `mtg/phase-wt.nosync/sweep`), cut from phase commit 14c2535128. Not pushed, not merged.
- Brief: `code/sweep_brief.md`. Starting data: the card and coverage data of the ORI/FDN/DSK run.
- `code/gaps.py` lists the flagged cards of each set's booster pool; each flag is judged against the Oracle text. Fixes are written by shared cause, commons and uncommons first.
- Builds and tests run as batches in the night queue (`306-cardfix-N`, N from 11), written by `code/mkbatch.py`.
- Flagged at the start: TRK 49 of 341, FRA 7 of 295, HOB 10 of 193, MSH 38 of 339.

- **Since 13:35 on 2026-12-22** the sweep runs as two writers and a tester (`mtg/SWEEP_PLAN.md`, `mtg/tools/card_tester.py`), asked for by the user. Writer `a` (`tzgolk/cards-a`) has TRK, FRA, HOB and MSH; writer `b` (`tzgolk/cards-b`) starts at SOS. Only the tester moves `tzgolk/fix-sweep`. Flagged at the start: SOS 20 of 346, TMT 17 of 215, ECL 17 of 298, TLA 23 of 347, SPM 20 of 232, EOE 21 of 321.
- The tester was tried first on a toy repository with a stand-in for cargo: eight hand-overs (good, clashing, not compiling, failing a parser test, losing a card, and two that only fail together). Each guilty one came back and the innocent ones were accepted.

## Decision rule

- A card counts as fixed only when a test of its behaviour or its parse has passed.
- After each data regeneration the full list of supported cards is compared with the starting data, and every card that lost support is explained or repaired.
- A flag is a false alarm only if the parse was read against the Oracle text and is right.

## Results

**Interim, 07:25: nothing passes yet.** 11 commits on `tzgolk/fix-sweep` (HEAD a2dc403831), about 3,400 lines added, with 32 new engine card tests (20 MSH, 12 TRK), all untested.
- `306-cardfix-12` (commit c3dc46dca2) failed: a compile error in `casting_costs.rs` stopped the engine tests and the data regeneration, and the parser test program aborted.
- `306-cardfix-13` (HEAD) is queued behind the play check of the ORI/FDN/DSK fixes.

**Interim, 12:56 (state for a restart).** Branch at 25ced1bec0, everything committed. It includes the faster engine (merged in f6a4f78466).
- Flagged cards in the pools, from the card data of `306-cardfix-17`: TRK 49 -> 21, FRA 7 -> 3, HOB 10 -> 6, MSH 38 -> 11. Not yet known: how many of the 41 left are false alarms, and whether any card lost support.
- Parser tests at 25ced1bec0: 14,288 passed, 0 failed, including the `distribute_cardinality` test that ran out of stack before.
- **Untested:** the engine and AI tests at 25ced1bec0 (`306-cardfix-17`, paused for another compile and due to start over). Batch 15 (0632024189) had four new failures to confirm fixed: `teamwork_modes`, `taster_of_wares_reveals_exactly_x_and_exiles_one_of_them`, `patient_naturalist_creates_no_treasure_when_a_land_is_put_into_hand`, `a_divided_override_announces_its_own_targets`. The last still failed at f6a4f78466.
- **Stacked on top:** `tzgolk/fix-shelved` (the fixes shelved on 2026-12-16), see `2026-12-22-phase-shelved-fixes-merge`. Neither branch is merged into `tzgolk/base`.

**Interim, 14:20: the first four sets are written, not yet tested.** Writer `a` handed over a-001 to a-022 (a-009 and a-016 were wrong hand-overs, replaced by a-010 and a-017). "Batch 18" fixes are those up to 56d4353277, whose full test is `306-cardfix-18`; "handed over" fixes still wait for the tester. Nothing in this table counts as fixed until its test has passed.

| Set | Flagged | False alarms | Real | Written, in batch 18 | Written, handed over | Left |
|---|---|---|---|---|---|---|
| TRK | 49 | 6 | 43 | 22 | 15 | 6 |
| FRA | 7 | 4 | 3 | 0 | 0 | 3 |
| HOB | 10 | 1 | 9 | 3 | 4 | 2 |
| MSH | 38 | 7 | 31 | 21 | 6 | 4 |
| TLA | 23 | 8 | 15 | 0 | 13 | 2 |
| EOE | 21 | 6 | 15 | 0 | 12 | 3 |

Handed over: TRK Melkotian Adjudicator, Obsidian Order Operative, Gabriel Lorca, Seven of Nine, Tell Me What You See, Elim Garak (a-001), Jett Reno (a-002), Dr. McCoy Surly Surgeon (a-004), Species 8472 (a-005), Dominion Saboteur (a-006), The City on the Edge of Forever (a-011), The Wrath of Khan (a-013), Bones McCoy (a-020), The Inner Light (a-021), Lwaxana Troi (a-022). HOB Old Fat Spider (a-007), Desert Were-Worm (a-012), Tom, Bert, and William (a-017), Bilbo (a-018). MSH Agent Maria Hill (a-003), Shang-Chi (a-008), Mjölnir (a-010), Nick Fury (a-014), Black Panther (a-015), Iron Man Armor (a-019). TLA (a-023 to a-033, added later the same day) Unlucky Cabbage Merchant, Earth Rumble Wrestlers, Zuko Conflicted, Waterbending Lesson, Combustion Man, Crashing Wave, Foggy Swamp Visions, Boiling Rock Rioter, Avatar Destiny, Mirrorwing Dragon, Hama, Scout's Warning; Fire Lord Sozin is covered by writer `b`'s 7d2942fed6. EOE Sunken Citadel, Steelswarm Operator (a-008), Codecracker Hound, Mental Modulation (a-034), Cut Propulsion (a-035), Pain for All (a-036), Requiem Monolith (a-037), Zero Point Ballad (a-038), Syr Vondam (a-039), Blade of the Swarm (a-040), Blinkmoth Nexus, Inkmoth Nexus (a-041). Pain for All can still aim at the enchanted creature itself, which "any other target" rules out.

False alarms: TRK Lore, Spock, Zero, Dr. Beverly Crusher, Mogis, Thada Adel; FRA Command the Stage, Samut, Face Yourself, The Theorist; HOB Last Light of Durin's Day; MSH Spider-Man To the Rescue, Leader, Taskmaster, World War Hulk, Massacre Girl, Storm Force of Nature, Cosmic Cube; TLA Aang's Journey, Dai Li Indoctrination, Earth Village Ruffians, Lost Days, Ruinous Waterbending, Tolls of War, Toph the First Metalbender, Zhao the Moon Slayer; EOE Auxiliary Boosters, Squire's Lightblade, Roving Actuator, Mystifying Maze, Nexus of Fate, Chorale of the Void.

Left, with the reason:

| Card | Why |
|---|---|
| Common Goal (TRK, c) | Works except when one limited prevention shield is split among several damage sources; the engine refuses that case on purpose. |
| Captain Benjamin Sisko, The Caretaker (TRK, r) | Work, but a free cast doesn't offer a card's prototype form. |
| The Holodeck (TRK, r) | Playing a card straight from outside the game isn't possible in the engine; supporting only the graveyard half would be wrong. |
| Q, Stacking the Deck (TRK, m) | A copy of a card can only be cast for free, never for its cost. Same gap: Demilich, Zethi, Nashi. |
| Sen Triplets (TRK, m) | Three unread clauses on one mythic; not tried. |
| Extrapolate the Impossible (FRA, r) | No "different names" rule and no opponent's pick for cards from outside the game. |
| Uldaros Theorix (FRA, m) | Needs "up to one target of each card type" plus casting several copies under one total mana value. |
| Flesh Duplicate (FRA, m) | Wrong only when it copies a creature that already has vanishing; a copy change can't carry a condition. |
| Getaway Barrel (HOB, r) | No random pick among looked-at cards. |
| Flameshape (HOB, m) | "If you control a Wizard" is checked once, not when the card is played. Same gap: Possibility Technician. |
| Iron Fist, Living Weapon (MSH, u), Ms. Marvel, Kamala Khan (MSH, r) | A granted ability that names the card that granted it as its damage source; the parser refuses it on purpose. |
| Storm, Windrider (MSH, r) | No filter names every creature the triggering spell targets. |
| Concerted Effort (MSH, m) | Shares every keyword except landwalk and protection. |
| Allies at Last (TLA, u) | Same shared-shield case as Common Goal. |
| Diligent Zookeeper (TLA, r) | Gives a plain +1/+1: no count of one creature's own creature types exists, and adding one touches about 50 places for one rare. |
| Timeline Culler (EOE, u) | "Warp—{B}, Pay 2 life" and casting it from the graveyard for warp: the engine's warp cost is mana only, and changing that touches about 25 places in casting. |
| Close Encounter (EOE, u) | Its extra cost may choose a warped card in exile. The engine has no cost that chooses from exile and does not mark a card as warped. |
| Weftwalking (EOE, m) | "The first spell each player casts during each of their turns" for free is not read. One mythic, not tried. |

**Stopped by the user, 14:46** ("we're thinking of switching off phase and i want the threads"). Writer `a` (`tzgolk/cards-a` at a6a202d0b5) had reached Final Fantasy, writer `b` (`tzgolk/cards-b` at ec7db3371a) Tarkir: Dragonstorm. Their hand-overs wait in `mtg/data.nosync/sweep/inbox`. **None was ever compiled or tested**: the tester was still behind `306-cardfix-18`, which did not finish. `tzgolk/fix-sweep` is unchanged at 56d4353277. Notes on each card: `mtg/data.nosync/sweep/writer-a.md` and `writer-b.md`, copied to `code/`.

## Verdict


## Next

**On hold until the user decides about phase.** To go on: `trainctl.py start night` and `start cards`, then start the writers from their notes (`mtg/SWEEP_PLAN.md`).

1. Read the results of `306-cardfix-18` and of a-001 onwards, repair what fails, and turn the two "written" columns into "fixed".
2. Next sets (claimed through the tester), one at a time per writer. See `mtg/tools/card_tester.py status` for who has which set.
3. Merging into `tzgolk/base` is done by the session that runs the shelved-fixes merge, not by the sweep.

## Sources

