---
id: 2026-12-22-mtg-engine-switch
title: Moving the player from phase to the Antikythera engine
area: mtg
kind: test
status: running
started: 2026-12-22
ended: 
machine: mac, pc
asked_by: user
recorded: live
related: [2026-12-22-infra-antikythera-test, 2026-12-22-infra-fast-engine-survey, 2026-12-22-infra-compact-fdn-engine, 2026-12-22-mtg-model-small-tests]
---

## Question
User, 2026-12-22: "the switch can run into the holidays, as long as you're still able to start training when it finishes. Okay yes start the switch, use agents as needed. Pause anything that's running except tests that
everything still works. Make sure everything is perfect." Can the model train on Antikythera with the same inputs, the same floor and the same rules as on phase, and how much faster is that?


## Setup
- Antikythera 55367f25, our branch `tzgolk/base` in `mtg/antikythera.nosync` (not in this repository, like phase). Our layer: `mtg/aky`.
- **The net sees and does exactly the same as on phase**: same observation bytes, same action ids, same option features. So a net trained on the new engine can be tested in phase, against phase's AI, the old net and the
  puzzles there. phase stays as it is, as the second opinion on rules and as the way back.
- Rules: every FDN card read against its text; positions with random boards played out in both engines (the harness of `infra-antikythera-test`, extended).
- Work by agents, each part checked by another that didn't write it.


## Decision rule
Set before any result. Training starts on the new engine only when all of these hold:
1. **Rules:** in the comparison on random FDN boards, no difference is left that is Antikythera's fault, except ones listed by name with their harm; two rounds in a row with new seeds find nothing new.
2. **Inputs:** in positions set up the same in both engines, every input byte, action id and option feature is the same, or the difference is listed with its reason.
3. **Floor:** the puzzles score at least what they score on phase (floor 31/31, flash 4/4, easy 20/20, medium 16/20, hard 16/20, open 6/6), and in the same positions the bans and forced plays are the same or explained.
4. **Whole games:** the same agents against each other give the same win rates in both engines within 2 standard errors (floor against random, old net against floor), and game length, mulligans, attacks and blocks are alike.
5. **Sound training:** no crash, stuck or endless game in 100,000 games; under 1% cut off; replay from (deal, actions) exact; parity between the player's net and the trainer's below 1e-3; Mac and PC play the same games.
6. **It learns:** a short trial beats its own start, and its net keeps its strength when it plays in phase.


When they hold, the small tests (`2026-12-22-mtg-model-small-tests`, arms and rule unchanged) start on the new engine. The long run doesn't: the user, 2026-12-22: "ask me before the long run".

## Results
Started 2026-12-22, about 15:00.

**Tools** (commits ca892e7, adc6d54). Runs, matches, reports and code sync work with both programs, and none mixes them silently.
- `selfplay/tools/trainctl_test.py`: 26 tests pass, with two computers played on the Mac: first set-up of Antikythera on the second one, cut-off attempts, own commits and edits kept, PC update with a stand-in for cargo, runs changing hands. Six deliberate faults in the sync were each caught.
- `mtg/tools/engine_tools_test.py`: 14 tests pass. For phase, `model_tests.py` writes the same arms and matches as before, plus one check of the programs.
- The real Antikythera checkout (33,496 files) came over in 3 s between two folders on the Mac, with no file different.
- Not tested: anything on Windows, and a real `aky-play`, which didn't exist yet. A two-iteration trial used phase's `mtg-play` under that name.
- Found on the way: sampled games that hit phase's clock were shown as "unknown" on the dashboard; now as `time_cap`.

**Tools, after an outside check** (18:00, commits c642ea5 and 22f0b65). The check found 16 faults: the tools told the engines apart by program name only, so an old build or another engine commit could play unnoticed. All are fixed, each with a test.
- Programs now say what they were built from (`aky-play built`), and `start`, `switch`, helpers and the PC update compare that with the checkouts. The tools follow the engine folder that `mtg/Cargo.toml` names.
- `trainctl_test.py`: 45 tests pass; `engine_tools_test.py`: 23. Putting 24 of the old faults back one at a time, each was caught (`code/tools/mutate.py`).
- `mtg-play` plays as before: the arenas of `arenas.sh` (one thread) are equal byte for byte, the spec but for the new `sources`.
- Tried for real on the Mac: the layer checkout came over to a second folder and server in 4 s with the same content; the trainer ran 4 iterations of 30 games with `mtg-play` and wrote down a change of program.
- Not tested: anything on Windows, an iteration with `aky-play` (its games aren't written yet), and phase's new notes for games that end stuck, rejected or at the decision cap (none came up). No server was restarted; what to restart is in `mtg/ENGINE_SWITCH.md`.

**Layer, skeleton** (`mtg/aky`, 16:10; module map, contracts and six work packages in `mtg/aky/README.md`). It compiles; the bodies are still to be written.
- `mtg-play` is unchanged by it: with the shared maths of `mtg-ai` opened up, 120 games with fixed seeds (heuristic against random, floor against floor_random; one thread) give logs and results equal byte for byte, and the same spec and entities. Script: `code/architect/arenas.sh`.
- Speed of the bare engine in our workspace, 4,000 random FDN games on one thread, median of three: 0.70 ms a game in its own workspace (`code/architect/standalone`), 0.79 with our release profile, 0.73 with one codegen unit for the engine alone (chosen). Same games in all three.
- The engine has no Cruel Tutor and no Empty City Ruse, so floor puzzles F20 and F23 can't be played yet; F15 asks to take back a cast. Without the two cards at most 28 of the 31 floor puzzles can pass, not the 31 of decision rule 3.
- 475 of 137,444 human decks name a card the engine lacks.

**Layer, skeleton, after an outside check** (18:30, commits 95912c8 to 2a314ac). The check found 24 problems in the contracts and tests; none is left open in them, but what they check is still mostly unwritten.
- `mtg-play` is unchanged by the skeleton: 60 arena games in five setups equal byte for byte; in 24 recorded games with 2,986 decisions every input equal but for the order of the sparse ids (it differs between two runs of one program too), log probabilities within 6e-5. Scripts: `code/critic-skeleton`.
- The worst: the leak check compared a copy of the game's own decision with itself, so it couldn't fail. It now reads options, inputs and floor verdict anew from the dealt world's engine, and fails if hidden cards don't change.
- 73 positions reach every kind of question FDN's cards ask, 28 of the engine's 48; the other 20 no FDN card asks; shown on the bare engine (`mtg/aky/tests/positions.rs`). Not yet shown on phase.
- Puzzles on phase again, agent `floor`, three runs each: floor 31/31, flash 4/4, easy 20/20, medium 16/20 (not M05, M12, M16, M18), hard 16/20 (not H05, H06, H09; H17 in one run of three), open 6/6. By name in `mtg/aky/tests/puzzles-phase.json`; the test goes by name, not by number.
- F15 can't pass on the new engine whatever is built (casts can't be taken back), so decision rule 3's 31/31 can't be met to the letter: at most 30. The user had it taken out of the set (2026-12-22, about 21:00: "get rid of the puzzle that doesn't work anymore"), so the floor set is now 30 puzzles, and rule 3 asks for 30/30. Phase solved it 3 times of 3; its other results are unchanged.

**Floor: rules, sure losses, puzzles** (W6, 19:00, commits 4a48791 to the one with this text). The rules are shown to be phase's; sure losses and puzzles are written but have never run, since the layer isn't there yet.
- Rules: 1,500 of phase's games (heuristic, random and floor players, seeds 1001 to 2500), 171,425 decisions with a choice, judged by phase's floor and by ours on the view of the same decision: **0 differences** in bans, forced plays, advice, their reasons and their order. The board's count, "idle", "can answer" and "by the numbers" are equal at each of them too. Ours used phase's look-aheads, so this proves the rules and the view, not our look-ahead (W5) or our doom.
- Every reason of the floor came up (rarest: `loses_now` 11 times, `lethal_attack` as a forced play 14) but `play_first`, which is never asked here. 545 decisions a view can't hold (phase's payment questions, both kinds expected) weren't judged. Six games hit phase's clock.
- The comparison can fail: eight small faults put into the view are each noticed within 12 games.
- Sure losses: 14 positions with what must be called lost; phase's doom says exactly that. Ours is waiting to be run on them (`mtg/aky/tests/doom.rs`).
- Puzzles: all 101 but F20 and F23 (cards missing) can be set up on the bare engine; goals are tested by hand-made ends. None has been played.
- `mtg-play` is unchanged by opening five more functions of the floor: arenas equal byte for byte, the spec but for `sources`. Script and counts: `code/w6-floor`.

**Check of W6** (floor rules, sure losses, puzzles; by an agent that hadn't written them, 20:45, commits be6822e to the one with this text). No error was found in what the rules say. The sure losses missed some (never a false one), now mended. Holes were found in how all that was shown, and are closed. Scripts and counts: `code/w6-check`.
- The builder's comparison never saw the plays the floor forces, nor most bans that leave one option: its floor players had the floor in the game, which plays those by itself. Now no seat has. Steps are made from our view instead of taken from phase; decisions with a Treasure to pay with are judged too; phase's AI, mixed pairs and nets play as well; and there are crowded boards of random cards with 1 to 8 life, where the rare rules speak.
- Rules again, new seeds: 6,000 boards, 1,000 games of five pairs, 150 games with an old net: 262,623 decisions, 260,779 with a choice judged by both, **0 differences**. Rarest reasons now: `lethal_attack` forced 22 times, `loses_now` 85, `wins_now` forced 104. Not judged: 802 questions about mana, which only phase asks.
- 17 small faults planted in the view: all noticed. (First strike, counters, mana value and summoning sickness aren't read by the floor.)
- Sure losses had never run. With a rough stand-in for the layer in a private copy they do: the 14 positions come out right, 5 new ones too (a creature sacrificed for mana, one that blocks two, a counterspell to be drawn). 30,000 random boards with an attack or a burn spell, 10,096 of them the same question on both (two named boards counted once per run): 2,359 options dead on both, 168 on phase alone, 62 here alone. Phase alone: in 160 every option is lost here, and then none is called dead; in 8 our 400 questions don't suffice, with 100,000 we say the same. The test proves one of the two for each. Here alone, where looked at (10): true losses behind a payment phase doesn't look through. Each option we call dead was played on 200 times by chance: 485,200 games, none survived.
- A mistake of the check itself: its random boards test first failed (28 on phase alone, limit a twentieth of what both see), and the limit was raised to a tenth after a look at 7 boards. Put right the same evening by the proof per option above. That showed what the limit had hid: this engine asks for the order of my triggers when several creatures die at once, which counted as "may live". Now every order is looked at.
- Puzzles, same stand-in, whole program: `heuristic` and `allin` pass the same puzzles as on phase but for F20 and F23 (cards missing), F08 and F26 (need the look-ahead) and H17 (3 of 3 here, 1 of 3 on phase; both targets score the same, so the first in the list is taken, and on phase the order follows the shuffled card numbers). All 99 start from phase's board, field by field.
- Errors planted in the code: 53, one at a time. The builder's and the first new tests missed 13, of which 8 have a test now. 5 still go unseen: 3 change nothing that can be seen (a second look at the damage step, which split comes first, attacks at planeswalkers), one needs 30 mana for X (only its small function has a test), and one, a drawn game counted as a loss, has no test.
- `check floors` called a position equal when no option of one side had the other's words, so that nothing was compared: 23 of 74 with the stand-in. It is a difference now.
- One panic in a look-ahead cost the whole verdict; on phase only that option's. As on phase now, counted as before.
- **Still open**: all of this about sure losses, puzzles and `check floors` is with a stand-in, not W3's layer, W4's game and W5's look-ahead. The tests are in the repository, ignored until those are there.

**Encoder** (work package W2, 19:30, commits 169a3b7 to dd772d2). The inputs made from a `View` are phase's own on every decision compared.
- `aky-play check encoder`, 4 x 2,000 phase games (seeds 0 and 10000 as it is, 2000 and 12000 with `MTG_COMBAT_OBS=1`; heuristic with 10% random moves, random, modes STEPS and FLOOR on both seats): 943,936 decisions and 2.78 million rows, no difference in any byte, sparse id, action id, critic input or heuristic score. 284,680 of them steps of an attack or block, 196,924 with the floor's advice, 11,918 with options struck; 469,464 asked without a floor were compared once more with advice made up. 41 kinds of question; two came up once only (`CastingVariantChoice`, `ReplacementChoice`).
- The last 2 x 2,000 games also compared the fixed parts of each declaration field by field, and at 200,706 decisions the view read anew from a world of the game (`from_phase::position`, which the reader's tests use): all equal.
- 2,936 decisions (0.3%) can't be put in a view and weren't compared: 1,760 with a payment mode, 1,176 mana payments, both foreseen. In 236 rows phase leaves out a number that equals a card's id; we write it in games, as decided.
- Can the check fail? 18 errors planted one at a time (`code/encoder/mutants.py`): 14 found by the games, 3 by unit tests. One can't be found: owner or controller of a card in exile, never different in these games.
- FDN's games never showed a creature kept from attacking, damage "as though unblocked" or a face-down card. The first two have a unit test with a board made by hand, not a comparison with phase; the third has none.
- Speed with the computer busy (load 23 to 38), one thread: 4.2 to 5.4 us per decision for ids, scores and all inputs, phase 17 to 21. With less load, on three threads, 2.6 to 3.5. The target of 4 us has yet to be measured on a quiet computer.
- The golden file (299 decisions, 2.7 MB) isn't in git: `*.jsonl` is ignored, and its decks come from the human deck data. `aky-play check golden --games 400` makes the same file again.

**Layer: the reader** (W1, 19:45, commits 3cb021a to the one with this text). The same position in both engines gives equal views, wherever it can be tested without the layer's own part (W3), which isn't written yet.
- Tables: all 285 FDN cards the engine had read the same in play, hand, graveyard and exile, but for one named field of Quilled Greatwurm; 228 abilities carry phase's number.
- Positions: 74 with a phase side, all asked as written there, all views equal field by field. The question's name, the options, the mulligans and what was decided before came from phase. The two acceptance tests that go through the layer (`both_engines_give_the_same_view`, `a_view_holds_nothing_hidden`) **don't pass yet**: they stop at W3's `todo!`.
- 3,000 crowded boards of random cards (main phase, attack, block, after it): no difference. 4,000 boards on which one side casts its hand: 27,600 views at 21 kinds of question, no difference; 2,513 boards came to their end, the rest stopped where the engines ask different things. Lists: `results/reader/`.
- Casting found two faults of the reader that no still board showed, both mended: a spell's effect waiting on one creature (Fleeting Flight, Fiery Annihilation) counts as a rule of it, "if it was kicked" doesn't on a token.
- Nothing hidden: the engine dealt a world at each of those 27,600 questions, 20,559 with another hand; no view changed.
- Left out of the comparison and counted: which of several mana sources a cost taps (14% of the views; the engine doesn't tap in phase's order yet), the order after a shuffle, and three boards where the rules differ (two faults of phase: Authority of the Consuls, Embercleave under protection from red; Progenitus milled, accepted).
- Speed: 2.9 us a view plus 0.5 us for the state shown, 200 random games, one thread on a busy Mac; the target was 3 us for the view.
- Two more deliberate differences got a row in `mtg/ENGINE_SWITCH.md`: Banner of Kinship while its type is asked, and the other player's triggers while I order mine.
- Tests: `mtg/aky/tests/{tables,reader,boards,reading}.rs`.

**Layer: questions and options** (W3, 23:00, commits 0f12b08 to the one with this text). Whole random games run through it, with every question known. Not yet checked by another agent.
- 1,000 random games (half with people's decks, half with any 24 cards), and 3,000 with people's decks: every move accepted, no unknown question, a look-ahead copy with the same moves at every seventh question. 27.4 turns and 662 engine steps a game (reading notes: 26.3 and 633). Counts by kind, and why some differ: `mtg/aky/README.md`, W3.
- The 1,000 games found nothing more; the 3,000 found one card outside the table (Sun-Blessed Healer returning an Aura), mended by asking what the effect does, not which card it is.
- Attacks and blocks that aren't legal as wished: 1,500 boards of awkward creatures on both engines, 9,987 such attacks and 1,045 such blocks, all made into what phase makes of them. The first run differed in 82 declarations of 11,844 (300 boards), three faults of ours, mended. With FDN's cards only one of them can come up: two creatures that must attack (Flamewake Phoenix, Juggernaut) and a planeswalker to attack.
- **Two tests wait for the engine** and are marked so: a search for "a card" can still find nothing, and Flamewake Phoenix's {R} is offered to a player who can't pay it.
- Speed: 13.4 us to go on to a question and list it, computer busy, so no valid figure; the target was 3. By the count, 4.6 steps of the engine for each question.
- Three more deliberate differences got a row in `mtg/ENGINE_SWITCH.md`: the unpayable offer, triggers whose order can't matter, blocks beside a creature that must block.

**Rules, before the first full round** (17:20). Six readers checked all 286 FDN cards against their text; a tester (`code/rules/`) plays random boards in both engines.
- Fixed on `tzgolk/base` (189b40e7 to 6b1d48ca): "artifact, enchantment, or creature with ..." (13 cards wrong in the whole pool), searches for "a card" that could find nothing (63 searches), Temporal Manipulation added, an adjective said once before a list of subtypes (8 cards, none of ours). Antikythera's tests: same 164 pass; scenarios 32,038 before, 32,081 after, 0 failed. One of its own scenarios relied on the last fault and was corrected. Scripts: `code/rules-known-faults`.
- Tester, 9,000 positions (seeds 100, 200, 201), about 196,000 end positions: nine more faults of Antikythera, first among them lifelink on several creatures counted as several gains; five of phase. The readers found 34 suspects, some of them the same. None of these counts as fixed until a round says so.
- A usage limit stopped the work from about 16:25 to 17:20. Five more fixes were committed before it (eaace83f to abd9c382).

**After the merge of the PC's floor advice** (2026-12-22, 23:40; `results/floor-merge.txt`): the floor's rules say what phase's say in all 30,252 decisions of 300 new phase games, on phase's own look-aheads, and the inputs are equal in all 23,227 decisions of 200 more. The five new hints came up 448 times or more each. First 200 games for the Mac/PC comparison, on the engine before its corrections: hash 8e07fc122a4ffe6d.

**First copy on the PC** (reported by the PC's session): one `sync-code mac` set up Antikythera at 84ec2a51; everything built on Windows without a change (25 min 35 s with four threads beside a training run); the same `check sound` gives the same hash, 8e07fc122a4ffe6d, and the same counts (126,463 decisions, 200 games). To be repeated with the corrected engine.

**Game and program** (W4, until 00:05 on 12-23). `aky-play` plays whole games with every player, floor and old nets included. Not yet checked by another agent. Scripts `code/w4`, output `results/w4`.
- Tests: 22 of 22 pass (`tests.txt`). Last round on the final code: 1,200 games replayed and 600 games searched for leaks (75,589 worlds with other hidden cards, in 58,086 the hidden cards did change), no failure; 91 of 91 positions read alike.
- `check sound`, 6,000 games on the final code: **10 fail, all by Run Away Together**, cast without two legal targets and taken back. The mend is on `tzgolk/base`, not yet merged into the layer's branch.
- 20,000 games before that: 16 more by the same card, and 2 by a question without a name (Lathril's ten Elves, mended since). An Aura coming back when its exiler leaves was mended the same way. 8 games of 20,000 met a limit.
- `leaks` and `replay` used to fail on any note. They now let pass a limit met and options without a place, count them (`limits`), and fail from one game in 100. The reason was one leak game that met the object limit in a world played on; the last round had 2 such notes in 600 leak games.
- Both engines side by side: floor against floor_random, 1,600 games each: 0.808 of games won here, 0.820 on phase (z -0.8). An old net (play-steps i00080) against the floor, 600 each: 0.714 and 0.753 (z -1.5). Turns, attackers, blocks and mulligans alike. The net seems to cast fewer quick spells here (z -6.5); that is phase counting 2.2 casts a game that are taken back, without them z is 1.3. Who starts differs on purpose.
- Planted errors: 14 of 15 were caught, two of them only after new tests. The 15th, a step limit too low, got a check afterwards and wasn't planted again (`planted-errors.txt`).
- Speed, computer busy, so no valid figure: 1.3 to 1.5 ms a random game (target 2.5); settling and listing 4.2 to 4.6 us (target 3, missed). By the count, 19 million instructions a random game with inputs, about 200 million a floor game.
- Not done: the 100,000 games, a `ppo.py` run, Mac against PC, speed on a quiet computer.

**The corrected engine is in the player** (2026-12-23, 00:20; tzgolk/layer a238c266, which holds the rules rounds 1 and 2 and the fixes of the 12 points the review found). On the Mac:
- sound: 200 games from seed 1, hash 5edfaab2b8663cab (for the PC to repeat); 1,500 games from seed 910000: none failed, cut off or refused. In 2 of the 200 games an option had no name of its own (5 target choices).
- leaks: 5,151 dealt worlds of 40 games, none told the seat anything. replay: 100 games, none differ. reader: 91 of 91 positions alike. Floors: 91 of 91 alike.
- puzzles: easy 20/20, flash 4/4, floor 28/30, medium 16/20, hard 16/20, open 6/6. phase's records are the same but for F13 and F21 of floor, which passed there before the PC's five hints were merged: both ask for "no advice" at an attack that free_attack now advises. Without that hint 30/30. The two goals are to be brought up to date.
- training: three runs of two updates of 64 games (whole floor, no floor, facts only) go through; parity below 1e-6; in "facts only" just the facts' hints show.
- Not yet done: the whole-game comparison with phase (condition 4), 100,000 games (5), a trial that learns (6), two clean rules rounds (1).

**Engine: the review's 12 points, the rules branch and the wishes merged** (2026-12-23; `tzgolk/layer` a238c266, holding `tzgolk/base` 793970aa). Scripts and counts in `code/engine-merge/`; what changed for the play layer is at the top of `mtg/data.nosync/engines/notes/patches.md`.
- All 12 points of the review are fixed or shown to be meant, but for what is open below. Main changes: a cast or activation that can't be finished isn't offered (each option of a card that needs it is tried on a copy), "you may pay" isn't asked of who can't, and what was seen of a card stays known in a dealt world.
- Debug build: 2,000 random games with any cards of the pool and 500 with FDN decks, 1.8 million questions, no unforeseen one. All engine tests and the scenario corpus pass.
- Release, random walks with deals: 4,000 games, one cast taken back, which no player had been offered (Spelltwine's copy of Cancel).
- The walks found what the tests didn't: Molten Exhale castable off the opponent's Dragon, legendary sorceries off the opponent's legend, a Phantasmal Image dealt away. Each has a test now.
- Fifteen scenarios of the corpus had answered "you may pay" without the mana, or begun what can't be finished; their impossible answers went, all their checks stay.
- Object ids still tell which card a hidden one is, and a search lists the library in its true order. The layer must not use either. It sorts searches itself (`tests/layer.rs`); its use of ids wasn't gone through, and dealt worlds can't show such a leak, since ids stay with the place.
- Speed by instructions, against 84ec2a51: random games +3%, greedy games +4%, a look at every option +11%. 3, 2 and 6 points of it come with the rules branch.
- `mtg/aky`: all tests pass but `the_floor_solves_what_it_solves_on_phase` (F13 and F21, as above, not the engine's doing).
- Open: 157 of the 355 payments that differed from phase in the review's games aren't explained one by one. In 3 million payments with any cards of the pool, 9 tap more than needed (Gilded Lotus with lands that make two mana); none with FDN's cards.

**Tests on the PC from now on, before the conditions hold:** the user, 2026-12-23, about 00:05: "just give the pc the code so it can run them for now, I don't want it to be idle and the ak test is fast enough that it'll tell us more. continue to check everything on the mac here." So the floor parts test runs on Antikythera there now; its results are provisional until the conditions hold. Reported by the PC's session: built from 743afc14 and a238c266, the same 200 games give the Mac's hash (5edfaab2b8663cab), its server restarted at 00:24, and the test runs since 00:28 (job fq-lab, record `2026-12-23-mtg-floor-parts-test-aky`, on the PC until the next merge). In its pilots one game of 10,000 without the floor left the note "unforeseen". Replayed here (`mtg/aky/examples/undone.rs`): Etali's free casts, Essence Scatter chosen with them and then without a creature spell to counter; the engine left it in exile, as the rules say. Harmless (the leftover of round 2 that Etali's cards are picked before the first is cast); the note now tells such a cast from an unknown question. The same happened once in the first 45,000 of the 100,000 games here (deal 1020656: Etali, then Refute with nothing to counter); `check sound` counts such a game as failed, so its part of 5,000 (sound-04) is marked failed though the game was right.

**The PC's games on the Mac:** all 16,000 training games of its two pilots, recorded as deal and actions, replay here with the same result (`results/replay-pc-games.txt`). The long run still waits for the user's yes.

**100,000 games and whole games in both engines** (2026-12-23, 01:40; `code/whole.py`, `results/whole.txt`; program of 585818e, engine a238c266):
- 100,000 games, 57,962,953 decisions: no crash, no refused move; 18 cut off (all for more than 600 objects), 77 with an option without a name of its own. Two marked failed: Etali's free cast (above), and deal 1069035, where a creature still attacks a planeswalker that has left, which the check took for a card that doesn't exist (mended in the check by eb39dff).
- floor against floor_random, 4,000 each: A wins 0.815 here, 0.797 on phase (z 1.9). heuristic against random, 2,000 each: 0.810 and 0.814 (z -0.3). Turns, attackers, blocks, mulligans alike.
- **The old net (play-steps i00080) against the floor, 3,000 each: 0.729 here, 0.760 on phase, z -2.7: condition 4 isn't met.** Who starts isn't the reason: from the shares, A wins as often starting as not, in both engines.

**Why the old net wins less here.** Guess: on phase it takes 2.2 casts a game back, which can't be done here. Test, written before the result: the same 3,000 deals on phase with taking back forbidden (`check games --take-back no`). The guess holds if that win rate is within 2 standard errors of the 0.729 here and more than 2 below the 0.760; if it stays near 0.760, there is a fault to find. In between: more games.

**Result (02:08): the guess holds** (`code/notake.sh`, `code/notake.py`, `results/notake.txt`). The old net against the floor, 3,000 games each: phase 0.760; phase without taking back 0.727 (z -2.9 against that); Antikythera 0.729 (z -0.2 against phase without). Attackers, life and quick spells move to the numbers here too. Two parts played again as before gave the same games. So the net had learned to lean on a move that real Magic doesn't have either. For condition 4: met, with this one difference named. When nets of the two engines are compared, phase must be played with `--take-back no`, or its nets have a move more.

**Check of W2** (encoder; by two agents that hadn't written it, the first stopped halfway to free the computer; 2026-12-22 evening to 12-23, 02:50; commits fb9e21c, 35b2a86, 314c03e, d06d2a5, 825027f). The inputs are phase's own, on kinds of positions games seldom show too. One small fault was found in the code and mended, and the comparison itself had holes, now closed. Scripts and counts: `code/w2-check`.
- New: positions changed at random before they are encoded (`bend.rs`: stolen cards in exile, life below -20, crowds, any target), rows also compared as a game writes them, and `Decision::judged` with the floor's own verdict.
- 15,000 new phase games (FDN with people's decks and with any cards, DSK with any cards; with and without `MTG_COMBAT_OBS`; plain and other players; the last 1,000 with the merged engine and reader): 1,599,856 decisions, 5,196,095 rows, 853,234 changed positions, 114,600 verdicts put on, 54 kinds of question. **0 differences** in the final counts. The first run of seed 102000 reported one, a fault of the check (a cast taken back before the floor forces it); those 500 games were run again.
- The fault in the code: phase's own split of a *blocker's* damage came in the wrong place among the splits.
- Not compared, as foreseen: 8,644 decisions a view can't hold (6,952 mana payments, 1,692 payment modes).
- 62 errors planted one at a time: 57 noticed. Not noticed: one that changes nothing (`mean_all`), two about cards that FDN and DSK don't have or show (`command_deduced`, `hidden_creature_land`), and `sick_off` and `tapped_off` (cards that aren't on the battlefield), which W1's comparison of views notices.
- Bytes that never vary, even in changed positions: 28 of the observation (spare ones, steps and questions FDN and DSK don't have, "still to be asked" in twelve places) and 11 of a row; list in `union.txt`. An error in those would go unseen.
- The golden file was made anew: 2 of its 299 decisions differ from the old one, both "blocks declared" without an attack, which W1's check changed on purpose. It isn't in git.
- **Still open**: the speed. 1.5 to 1.65 us a decision against phase's 8.6 to 9, but others were working, so the figure doesn't count and the target of 4 us isn't shown.

**Check of W1** (reader; by two agents that hadn't written it, as above; commits ef8e6b0, afa5d0f, 47cfdc9, 825027f, 0210b12, eb39dff and the one with this text). Nine faults of the reader were found and mended, all by the new test that plays whole games in both engines. After that none in 27,000 games. Scripts and counts: `code/reader-check`.
- The test (`tests/games.rs`): random crowded boards played on over many turns by both seats, the same moves in both engines, views compared at every question both ask. The boards of before stood still or saw one hand cast.
- The faults: blocks counted as declared after an attack with nobody; "can't be blocked / can't block this turn" from something that resolved counted as a rule; an emblem's name; counters and leave to play of a card cast, or a land played, from exile; flashback given by an effect gone while the card is cast; tokens still in exile at a legend rule; the source of an ability shown by the question hidden; Banner of Kinship put in by Genesis Wave. Each has a position or a test. The crash the first agent had just found (an option naming something that isn't an object) was the test's: it took a token's number for a card's when a surveil of the same spell showed the token.
- With the engine as merged (a238c266): 18,000 random games (seeds 40000, 60000, 80000, 6,000 each) and 9,000 positions of the rules tester (`generate.py`, seed 777) played on: 1,140,266 views. 15,000 boards on which a hand is cast: 107,555 views, no difference. 92 positions, all equal.
- **Five of the 27,000 games still differ, and the test says so.** One fault of our engine: an effect finds its object again after it has left and come back (CR 400.7). The other differences are the engines' rules or the test's own doing, looked up one by one, named in `tests/walk/both.rs` and counted (182 games, each left at that point). Of these, 18 are faults of ours: Fishing Pole makes a Fish without a bait counter (15), and once each Abyssal Harvester's token that stays, a copy of a copy that loses its "except", damage before the choice how to prevent it. All of it is in `engine-requests.md` (8 to 12). The first-strike step for a blocker whose attacker has left, also found here, is mended (6).
- Faults of phase not in the rules team's list so far: Nine-Lives Familiar comes back to its owner, not to who controlled it as it died; Dreadwing Scavenger keeps what threshold gives it under Imprisoned in the Moon.
- Seeds 40000 and 80000 first differed in 8 and 4 games. The names for these were added after looking at each, and those games played again, not all 27,000: the views are counted from the runs before that.
- 64 errors planted in the reader (before the merge of the engine): 58 noticed. One got through because no position had a copy of a spell on the stack; it has now. The 6 left: a card the opponent is casting (I am never asked in the middle of it with FDN), a copy without cost, places of mana abilities, batches as fights, a land's colours under Imprisoned in the Moon (no FDN card shows a difference), and the counters of a land played from exile: the engine has them there by itself, so that line of the reader changes nothing in the two positions that reach it.
- Nothing hidden: a world dealt at the questions of the boards, 31,270 with another hand in the 6,000 boards of seed 60000 alone; no view changed.
- A token planeswalker that was attacked and has left: its attackers keep a number that no card has. That is no fault of a view and is allowed now, only there (test in `view.rs`).

**Look-ahead** (W5, by two agents one after the other, until 12-23, 05:40; commits 20b6e95 to e434e47 and the one with this text). It plays each option out as phase's does and says the same, but for named differences. Not yet checked by another agent. Scripts `code/w5-lookahead`, counts `results/w5/random-boards.txt`; how to use the tests: `mtg/aky/README.md`, W5.
- Tests on the final code: 9 of 9 in `tests/floor.rs`, with 56 positions, one or more for each effect and trap of the floor notes; `check floors` 93 of 93 alike; `tests/rules.rs`, `tests/doom.rs` and the unit tests pass; `check rules` 300 games, 30,769 decisions, 0 differences.
- Random crowded boards played on in both engines, every option's outcome compared: 2,400 boards (0-1599, 1800-1999, 2800-2999, 3200-3599), 62,075 options on the final code, **none differs unexplained**. 3,273 differ for a named reason, 1,240 of them because a budget ran out and a larger one makes them alike; the rest are known differences of rules (Chandra's 8 damage, Broken Wings, Make Your Move), other lands tapped, ties, or phase's own notes on a card. 757 were cut short by the budget and still differ: only hints, no fact is claimed from them. 33 of these have an outcome on one side only.
- Facts: 3,415 options called "does nothing", 104 sure wins, 537 wins unless answered. 164 options are called "does nothing" here and not on phase, because phase counts a note of its own as a change (a card's X, that an ability left the stack); each kind of note was looked at. In the earlier runs one more was cut short on phase: Swiftfoot Boots onto the creature that wears them already. It does nothing.
- Boards 0-3199 were run before the last change too (84,214 options); boards 1600-1799, 2000-2799, 3000-3199 only then.
- Faults found this way and mended: five triggers to put in order used up the depth, so Blasphemous Edict had no outcome; the same after a Day of Judgment, once both players order triggers; a discard or sacrifice of all there is counted as a question; leave to cast a card from the graveyard didn't count as a gain; sets were begun that too few cards were left for; a win the opponent could avoid by an option not read to its end was called one (phase does that).
- Fault of the test: phase's look-ahead overflowed the 2 MB stack of a test's thread on one board. Games give their threads far more.
- 27 errors planted: 25 noticed, some only after new positions. Not noticed: one that changes nothing, and one about the order of cards searched for, which matters for no FDN card. Planted before the last two changes.
- Found in the engine: Valkyrie's Call and Quilled Greatwurm (engine-requests.md 7 and 8, fixed since on `tzgolk/merge`). The boards ran on a238c266, where they still differ; to be repeated on the merged engine.
- Puzzles: F13 and F21 don't pass, as above, not the look-ahead's doing.
- **Still open**: the speed. About 0.16 ms an option, against some 13 on phase in an earlier run, but others were working, so the figure doesn't count.

## Verdict


## Next


## Sources


### The merged engine, from 2026-12-23, 04:45

- **Open engine faults (engine-requests.md 7, 8, 8, 9, 11): fixed and checked by a second agent**, which found and fixed two faults the fixes themselves had made (an Aura that dies with its creature; the source of an ability shown while a price is asked). 10 (Fishing Pole) is no fault of the engine as far as found: phase's card data is wrong. Only 1 of the 9 cases behind it was looked at. Branches `tzgolk/requests` (af132620) and `tzgolk/requests-layer` (236aad8c). Their 200 games of seed 1 still give 5edfaab2b8663cab.
- **Rules round 3 wasn't clean:** 72,000 positions, 10 new faults, 1 of them with FDN cards (the count of lands played by the player whose turn it isn't; only shown, no play was wrong). The last 12 FDN seeds showed none. The other 9 need Duskmourn or Kaldheim cards.
- **Rules round 4 (engine branch tzgolk/base, not the one we play on):** 114,000 positions, 42,000 of them with FDN cards; 17 new faults, all mended there. One needs only FDN cards (a win with Herald of Eternal Dawn counted as a draw), and the version for the long run already had its own mend of it. The other 16 matter once we play Duskmourn or Kaldheim: tzgolk/base has to be merged before that. 55 more faults of phase noted. The rounds were stopped here: a round 5 would only look at sets we don't train on yet.
- **Condition 1 is about FDN boards**, but the rounds had come to count faults of the two later sets too. From here the FDN rounds run apart, on the engine that will be trained on: branch `tzgolk/merge` (0991b55f: the layer, the mended requests, tzgolk/base at 7b29f6ea). Two testers at once with different seeds, a review of all engine changes and one of the comparison's blind spots; repeated until both testers find nothing that FDN cards can meet. Duskmourn and Kaldheim go on by themselves on `tzgolk/base` and don't hold up the first training.
- `tzgolk/layer` stays at a238c266, which the PC's floor test uses, until the merge is proven.

**Result of the first look (07:10): not clean, and worth it.** The merge itself is sound (corpus 32,408 passed, all tests, 5,000 whole games; it had broken two things, both mended) and our player passes its tests on it, but for puzzles F13 and F21 whose goals are out of date. Since 07:15 `tzgolk/layer` is at 1948e838 and main's player is built on it; the hash of 200 games is still 5edfaab2b8663cab.

The two testers (98,500 positions) and two reviewers (831 scenarios) found, that FDN cards can meet:

| Fault | Found by | Harm |
|---|---|---|
| Genesis Wave leaves an Aura without a host on top of the library, not in the graveyard | scenarios | certain, rare |
| An Aura put in without being cast may go on a creature with protection from it | comparison | certain, rare |
| Herald of Eternal Dawn: a game won is scored as a draw when the Herald dies at the same moment | comparison | certain, rare |
| A copy of an Abyssal Harvester token by Electroduplicate or Chandra loses its exception (request 12) | comparison | certain, rare |
| 1,000 finite triggers in a turn are taken for an endless loop: a draw | reading | certain, rare; new in our branch |
| A returned card seen by the opponent stays known after its owner plays another copy | reading | a small leak of hidden cards; new in our branch |
| Chandra, Flameshaper's -4 can't be used with zero targets | both | hardly any |

**The comparison program had a fault of its own** since 4f5c94d (`code/rules/README.md`, last section): it left most follow-up plays out. Round 3 ran with it. Mended; tester 1 ran its 57,000 positions again with the mended one, tester 2 (41,500) had the faulty one. Fixes of the engine and a second round with both testers are running.

### A training run stood still, 2026-12-23, 04:28 to 07:46

**On the PC, fq-l1 (floor test, arm L, seed 1) stopped in its 16th round:** one thread busy, the graphics card idle, three hours lost. Its nets and seed fetched from the PC, the same round stands still on the Mac too (`code/hang/run1.sh`), so it is the program and not the computer.

- **Cause:** in the floor's look-ahead, one effect made token copies of an Aura in a number that doubles, each copy looking for a creature among all the others. The limit of 600 objects was looked at only between two questions, and this never came to the next question. The 100,000 games before didn't meet it: random and floor players seldom build such boards.
- **Mended** (engine 41881b4e, main 0447b68): if tokens would take a game past the limit, none are made and the game ends as `object_cap`; a look-ahead gives that line up. The same 1,000 games take 7 s. 200 games of seed 1 (5edfaab2b8663cab) and 5,000 of seed 2100000 (afaa22d9e2595550) are the same as before.
- **Condition 5 is open again.** Tokens are only one way to do endless work in one step. Two agents now bound the rest, give a stuck game a stop of its own, and make the trainer play a stuck round again with another seed; a third tries to freeze it. After that 100,000 games again, also with a trained net, which builds other boards than the bots.
- The PC skipped fq-l1 and goes on with the other arms on its present program. What it had by then, three seeds each against B (no floor at equal time), 2,000 deals a seed, provisional: A (whole floor) 0.511, s.e. 0.003, ahead in every seed; V (advice only) 0.500; F (facts only) 0.478; N, one seed only, 0.512.

Also since then on main: "does nothing" is a ban only if the card or spell spent can't be of use later, else advice (5810f3c), so the reference hash of 200 games is now 0719b7fe4dec4c47.

### The player put together, 2026-12-23, 05:30 to 12:50

One agent, who hadn't written the parts, on the merged engine (41881b4e); main 5810f3c to 0274114 and the commit with this text. Scripts `code/together`, output `results/together`.

- **Every test of the crate runs and passes**: 168 with `--include-ignored`, none ignored for want of a part. The marks left say which data is needed.
- **"Does nothing" is a ban only if the card or spell spent is surely of no more use**, else advice (row in `ENGINE_SWITCH.md`). Read from the compiled cards: 50 of 286 FDN cards and 4,689 of 27,492 of the pool can use what is spent (graveyard, casts, deaths). Cards of the opponent's battlefield count too, so it softens a little more often than needed. `check rules` allows this difference by this reason alone: 53,444 decisions, none other; phase strikes 1,803 options there because they do nothing (986 at priority, 817 at targets), ours 1,674.
- **Omniscience** asks free first, then for the cost, as phase does (checked on phase itself).
- **Puzzles**: goals of F13 and F21 brought up to date; `tests/puzzles-phase.json` is new, from phase built at 5810f3c: floor 30/30, flash 4/4, easy 20/20, medium 16/20, hard 16/20, open 6/6. Here each puzzle does at least as well, by name, F20 and F23 included. With the reason for the attack taken out, both F13 and F21 fail in both engines.
- **Whole games, 5,000 each** with people's FDN decks: random (hash 3be16492ac3260c9, one stopped by the object limit), heuristic (9bcd9db6fcd5f7b6), floor (c176ee6f5e5b8b7f), floor_random (5aed1940406eb61e), and a mix of pairs (267c4c48f9209611). 0 unknown questions, 0 refused moves, 0 panics, 0 failed.
- **Check floors**: both floors on 149 positions (93 and the look-ahead's 56), 149 alike. The look-ahead's random boards, 400 more (3600 to 3999): 11,404 options, none unexplained, 93 cut short by the budget on one side.
- **Leaks**: 1,000 games, 123,407 worlds, another hand in 93,512, no failure. **Replay**: 1,000 games, **1 failed**: deal 9363, Refute cast for free by Etali and without a target when its turn comes. Known, as the rules say, harmless; request 14.
- **Views**: the five games that differed before (44612, 60332, 61776, 64499, 83846) are alike on the merged engine. 3,000 new ones (90000 to 92999), 150,464 views: one new difference, phase's fault (it doesn't double the damage of a sacrificed token under Twinflame Tyrant), named. Inputs: 47,927 decisions of phase's games, no difference.
- **The old net** (play-steps i00080) loads and plays: 0.7365 ± 0.025 against the floor in 1,000 games (0.729 before the merge).
- **Work per game**, in instructions, since the Mac was busy (seed 31, both seats alike, 2,000 games; start-up taken off; the net 50 games):

  | Player | before | after |
  |---|---|---|
  | random | 17.9 M | 17.9 M |
  | heuristic (400 games) | 11.4 M | 11.5 M |
  | floor | 97.8 M | 91.9 M |
  | floor_random | 253.7 M | 240.1 M |
  | old net with the floor, both seats | 188.6 M | not measured again |

- **Where a floor_random game's time goes** (sampled before the improvements): the floor 86%, 75% in the look-ahead. Copies of the game's state 38 to 40%, of that 12% the engine's own copy before an action that might ask in its middle; static effects 11%; looking for triggers 9.5%; listing 10%; `things` 8%; texts of effects 2.8%; reading the view 3.7%. A random game: 62% engine steps, 23% reading views.
- **Made cheaper** (125e84b, 2,000 games per player the same by hash): the last option goes on with the copy at hand, numbers are sorted instead of whole things, an effect's text is read once per ability. The largest cost left is the engine's: three of its reasons to copy ask the pool of 27,000 cards and not the cards in the game (request 13).
- **Planted errors**: 17, one at a time, in the new rule for spent cards, Omniscience's order, the look-ahead's order of things, what an effect says, sure losses, the limits and F13 (`code/together/plant.py`, `results/together/planted-errors.jsonl`): 16 noticed. The one that wasn't, a game that goes on after its tokens were cut, has a test now (0274114); it wasn't planted again. The step limit set too low, which passed unnoticed before (W4), is noticed.
- **Once more on main as it is now** (0c4e0a0: the five pieces of advice of 22 December are cut; output `r8-*`): all 168 tests pass; 200 games of seed 1 give the reference 8ba2dea4087d8f98; 149 of 149 positions alike; phase's 100 puzzles, built anew, come out as in the file, and ours at least as well; 5,000 games each: random and heuristic with the hashes above, floor 8a71cec477c5c877, floor_random a3acf141e3a76653, the mix dc8c9dbc01857886, again 0 failed, refused or unknown; leaks and replay, 300 games each, clean; the old net 0.7375 ± 0.025. A floor game takes 91.1 M instructions (floor_random not measured again). `check rules`, 300 games and 1,000 crowded boards: 54,540 decisions, 0 differences.
- **Open**: speed by the clock on a quiet computer; requests 12 to 14; doom's budget runs out on 8 of 168 boards as before; the layer, the game and the look-ahead were run and compared, not read line by line by a second agent. The 100,000 games are to be repeated once the engine's bounds are in (above).

### Check of the game and the program, 2026-12-23, 12:50 to 15:10

A second agent, which hadn't written W4. Programs: 0c4e0a0 for what was found, a77b13d with the mends (1610684, 7113a5a) for what was run again. Scripts `code/w4-check` (`compare.py` reads what `collect` wrote with the trainer's own reader and holds it against the log and `stats`), output `results/w4-check`.

- **Mended**
  - A search throws its worlds away, and their notes with them: a panic, a limit or a refused move in a world was a draw to the search and nobody heard of it. The game they were dealt from now has a closing note "worlds" that counts them. Seen at work in a search with the object limit at 86: six worlds stopped, one note, the same with 1 lane and with many. The game itself isn't cut off by it, and `model_tests.cut_off` doesn't count it.
  - A game whose last allowed decision ended it by the rules was a "decision_cap" draw instead of a win.
  - `check sound` never called an option without an id a fault for a seat with the floor, even with places free.
  - Four more variables that change `mtg-play` and do nothing here (`MTG_FLOOR_RESPONSES`, `MTG_CHECK_TARGETS`, `MTG_MAX_GAME_SECS`, `MTG_MAX_THINKING_SECS`) were ignored without a word; the program says so now.
- **The same games**: `check sound`, 200 games of seed 1, gives 8ba2dea4087d8f98 with one thread in another process, as with two before. (On main since a1337b4 it is fd41d4f72fd3cce8, with and without the mends here: that commit asks after an attack whose creatures died.) `collect`, 60 games with 64 and with 3 lanes: every game has the same log and the same rows to the byte, but for the net's log-probabilities, which differ by up to 2.4e-7 in 13 games, since a net's sums depend on the size of the batch. A sampled move could flip on that, very rarely; it is the runner's, the same for every game. Search in `collect` and `arena` with 8 lanes and with 2 or 1: the same.
- **Worlds**: from 24 games (half with the floor), 636 positions, 290 of them in the middle of a declaration: the world dealt from the game and those dealt from two other worlds of it, with the same seed, are alike in all inputs, the critic's too, for up to 25 decisions. The opponent's hand differed between the two other worlds in 476.
- **What the trainer reads**: `mtg-play` and `aky-play` with the same net (mt-a1 i00002, mode 4; play-steps i00080, mode 1), 12 games each: the same files, keys of `done`, entity table and spec but for `rules_version` and `sources`. PyTorch's log-probability equals the recorded one to 4.8e-7 in both. Rewards, log scores, `stats` winner and seats agree in all games; `run_analyze.py`, `game_length_check.py` and `model_tests.py` read them.
- **Limits**: with the object limit at 86, 3 of 60 games end in "object_cap": one note each, score 0 in the shard and the log, the same in replay and `stats`, 5% by `model_tests.cut_off`.
- **Odd inputs** (seeds near 2^64, bots and modes that don't exist, a rule that doesn't exist): right or refused in words. `MTG_MAX_OBJECTS=abc` counts as not set (`mtg_room`, both programs).
- **Planted errors**: 20, one at a time. The first 19, with the first of the new tests: 7 went unnoticed (no object limit, worlds that couldn't be dealt untold, block choices, blocks with nobody, forced decisions not counted, the floor's seed without the decision, modes of the seats swapped). "Tokens go on", which the agent before hadn't planted again, is noticed by its test in `tests/layer.rs` (in the first round only a mistake in a new test, since put right, spoke up). With the new tests all 20 are noticed (`planted.jsonl`).
- **Whole test suite** at a77b13d with 7113a5a: all pass but three. The golden file isn't in a fresh copy of the repository. `two_ways_to_crew_the_same_thing_are_told_apart` was another agent's, half committed. `a_declaration_is_put_right_as_on_phase` fails since a77b13d: that commit asks about two creatures that can do nothing alone, phase doesn't, and the test doesn't know that difference yet (boards 64, 133, 145).
- 2,000 games of seed 7000 with the mends: 0 failed, 0 unknown, 0 refused (eac7b193882011cc). Leaks and replay, 40 games each: clean.
- **Open**: `collect` with two threads (only one slot was free for hours; the shards of two threads are read by the same code); trouble in a world is counted by kind, without saying at which decision.

### Check of the layer (W3), 2026-12-23, 12:55 to 18:05

A second agent, which hadn't written it, read it line by line and held it against the engine. Commits a1337b4, 4ff15e5, a77b13d, 63f461a, 6af6a21, 2edb2de, 8f3f172, 5fdb261, be55a7c. The tool is a test of its own, `mtg/aky/tests/deeds.rs`: at every question the options against the engine's full list; one of them taken, and the state before and after against what `act` said; everything answered in silence; the same question in a dealt world. Scripts `code/w3-check`, output `results/w3-check`.

- **Mended, FDN**
  - Two Thousand-Year Storms: the first copy of a spell kills a token, the second may keep it as its target, and the view ended the program ("an option names an object of the state"). Now it says "no target" (once in the 7,500 or so FDN games played by then).
  - An attack whose creatures had all died or left was taken for an empty one: priority in the attackers step passed in silence, though both could act. The row in ENGINE_SWITCH.md had called it a wanted difference.
  - Creature types left out where the choice is forced weren't counted. Whoever chooses a type for another player (Mindslaver) got the types of their own deck.
- **Mended, DSK**
  - In a dealt world the opponent's face-down creature had another number, so options came in another order and views named other cards. A look-ahead or search that goes by the option's place would have judged another option.
  - Two creatures that can't attack or block alone, but can together (Toby's token), were never asked: a legal choice lost. phase doesn't ask either; a new row in ENGINE_SWITCH.md. The comparison with phase, red since a77b13d for this alone (19 of 1,500 boards), knows it and passes.
  - Questions of about 20 of DSK's cards and guests had no name of phase's; they have one, taken from its card data and code. A second ability to crew one Vehicle looked the same as the first.
- **Mended, any cards of the pool** (decks of 24 of all 27,000): "choose a card name" and an ability given to a card in the hand ended the program; a card with two land faces couldn't be played (refused); of equal cards found, which one goes where was asked with the same option twice.
- **Games on the final code**, random players: FDN 22,500 (people's decks, two colours, any 24 cards; 4,500 of them from crowded boards), DSK 11,500; 3.3 million questions. No unknown question, no refused move, no fault but one, the engine's: it doesn't foresee that Kaito's ninjutsu can bring the legend rule (request 15; 1 of these games, counted as unforeseen, 2 of the 12,000 before). In a debug build 1,500 FDN and 1,000 DSK games: clean.
- **Questions per game**, people's FDN decks: 108, of them priority 62.8, attacks 15.0, blocks 6.2, targets 9.2, surveil 1.02, searches 0.78, "you may" 0.71, top or bottom 0.25, X 0.07. The same as W3's count, but for mulligans and priority, which depend on how the random player plays.
- **Decks of the whole pool**: 1,000 games, 356 questions without a name (the table is for FDN and DSK) and 218 kinds of faults. Those looked at are effects the test can't follow (a colour named, mutate, clash); no more panics or refused moves in a release build. In a debug build two of the games run stop at an assertion in the engine's `deal` (request 18).
- **Planted errors**: 55, one at a time, 51 noticed (`planted.txt`): 18 by `tests/layer.rs` alone, 10 by `deeds.rs` alone. Five went unnoticed at first and have a test now (`planted-first.txt`). The four left change nothing that can be seen: a stack in a step where there is hardly ever one, a note that the next action overwrites, the order of types beyond 63, a shortcut.
- **Whole test suite** at 2edb2de: all 202 pass, the ignored ones too; four tests were added since, in `tests/layer.rs`, which passes (50). `check sound`, 200 games of seed 1: cbc7736f4eacbf20 (fd41d4f72fd3cce8 after a1337b4; the floor changed in between, another agent got the same new value, and I didn't isolate which commit moved it). Leaks and replay, 60 games each: clean.
- **Open**: requests 15, 18 and 19 to the engine; most faults of pool decks were sorted by kind, not looked at one by one; no speed was measured (the computer was busy).
