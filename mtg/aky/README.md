# aky: our play layer on the Antikythera engine

The same inputs, actions, floor and command line as `mtg/ai` has on phase, so that a net trained here plays there and the other way round.

- Why, and every deliberate difference: `mtg/ENGINE_SWITCH.md`. It is decided and wins over everything else.
- What each byte means and where the engines differ: the reading notes in `mtg/data.nosync/engines/notes/` (not in git): `inputs.md`, `engine-decisions.md`, `engine-state.md`, `combat.md`, `floor.md`, `tooling.md`, `patches.md`. Sections marked CORRECTED win over older text.

**State (2026-12-23, 09:30):** put together on the merged engine (`tzgolk/layer` 41881b4e). All tests of the crate pass with `--include-ignored`; what still carries an `#[ignore]` only needs data or some minutes. Numbers: the experiment record, "The player put together".

## Map

```
engine -- eng -- layer -- from_aky -- View -- encode, heuristic, steps, answers -- bytes, ids, rows
                   |                    |
                   +-- floor/lookahead, doom    floor/rules
game = all of it as selfplay::Game;  puzzle, check and bin/aky-play use game
```

| File | What | Who |
|---|---|---|
| `view.rs` | `View`: what a seat may know and may do, plain data | done |
| `act.rs` | `Act`: an option as data; its group, primary card, semantic id, cards named | done |
| `waiting.rs`, `names.rs` | phase's question names with their bytes; card names with vocabulary id and features | done |
| `eng.rs` | the one door to our patches of the engine; none is missing any more | done |
| `differences.rs` | the deliberate differences in options, by name; brings a view from phase to what ours must be (tests only) | done |
| `cards.rs` | tables per card and ability, made at the start | done |
| `from_aky.rs` | engine to `View`: `view` from the layer; `read` with the question's name and options given | done, checked |
| `support.rs` | positions for tests in both engines, the pairing of card numbers, moves in words; all inputs of a decision to compare (`Inputs`); golden lines | done; `support/there.rs` is phase's side |
| `from_phase.rs` | phase to `View`, for tests only | done |
| `encode.rs`, `answers.rs`, `heuristic.rs`, `steps.rs` | `View` to bytes, ids, rows; combat one creature at a time | done |
| `check_encoder.rs` | `check encoder` and `check golden`: phase's games, its inputs against ours | done, checked |
| `bend.rs` | for `check encoder`: phase's decisions with their position changed at random | done |
| `layer.rs`, `layer/asks.rs`, `layer/declare.rs` | which engine questions reach the seat, options and moves, silent and forced ones; phase's names for them; attacks and blocks made whole | done; read line by line, played and mended by another agent (W3, below) |
| `game.rs`, `check.rs`, `bin/aky-play.rs` | the game, large checks, the program | done; run and compared with phase by another agent when all was put together, not read line by line |
| `floor/lookahead.rs` | playing an option out in dealt worlds | done; run and compared with phase by another agent when all was put together, not read line by line |
| `floor/mod.rs`, `floor/rules.rs`, `floor/spent.rs`, `floor/doom.rs`, `floor/against.rs`, `puzzle.rs`, `words.rs` | the floor's rules, what a spent card may still be good for (`spent.rs`), sure losses, puzzles, options in words | done, checked |
| `speed.rs` | random games on the bare engine, to time builds | done |

## Contracts

1. **`View` is the border.** Encoder, heuristic, combat steps, answers and `floor/rules.rs` see no type of Antikythera. A view says what *phase* would show (top of `view.rs`), and both readers must give equal views for equal positions. A field that turns out to be missing goes into `view.rs`, described in phase's terms, and into both readers, in one commit.
2. **Seats are absolute** (0 and 1); `view.me` is the seat asked. **`Id` is a card's serial**: only order and equality mean anything. Creatures are ordered by `View::creatures`, options by `Act`'s own order.
3. **Options are legal and complete.** In `Opt { act, mv }`, `act` says what the option is and `mv` takes it. Moves hold at the same question of every world dealt from the game. A card that can be cast in several ways is one option; the way is asked next (`Move::Way`), as on phase.
4. **Read from `eng::shown`, step the engine.** At a question asked while something resolves, the engine's own state is the one from before it.
5. **No silent fallback.** What can't happen is counted and reported: `layer::Counts::unknown`, `floor::Trouble`, `eng::Unforeseen`, `Decision::unnamed`. `AkyGame::closing_notes` writes them; a clean game writes nothing. What may happen but changes a choice is a statistic, in every game's `stats`: `repaired` (a declaration put right, a creature that must attack), `cut` (options left out, creature types), `engine_steps`. A game that is stopped instead of ended writes exactly one note whose `kind` is its `end`: `decision_cap`, `step_cap`, `object_cap`, `rejected`, `panic`. `mtg/tools/model_tests.py` counts these as cut off, so a new kind of end belongs in its `CUT` too, unless it ends in `_cap`. A world that can't be dealt (8 seeds tried) is a stopped game `no_world` for whoever searches in it, and is counted in the game it came from (`undealt`).
6. **Only counts limit anything**, never seconds. Everything random comes from the game's seed through `speed::mix`.
7. **Nothing hidden leaks.** The true hidden cards are touched in two places: the engine's own steps, and `View::opp_hand` for the critic. The floor looks ahead only in worlds from `Layer::deal`. An option may not tell by its number or its place what the seat doesn't know (a search names the copy with the lowest number). Checking this means reading everything anew from the dealt world (`AkyGame::reread`), never comparing the copied decision, and showing that hidden cards did change (`check::Leaks::proves_something`).
8. **Speed.** Per decision: no strings, no hash maps, no `describe`, no lock on `names`; one pass over the battlefield per reading. The targets are below.
9. **Shared maths stays shared.** Need more of it? Make it `pub` or generic in `mtg-ai` and show that `mtg-play` still plays the same games (last section). Shared now:
   - `mtg_ai::combat`: `Prompt`, `Declaration`, `Fighter`, `fight`, `least_through`, `encode_fights`, `split_facts`, `target_facts`, `other_kills`
   - `mtg_ai::floor`: `Why`, `Verdict`, `Effect`, `Outcome`, `keeps`, `combat_step`, `lethal_from`, `pick`
   - `mtg_ai::answers`: `mark`, `places`, `add`; `mtg_ai::play`: sizes, places, `spec`

10. **A deliberate difference has a name.** Every one is a row of ENGINE_SWITCH.md's table; one that changes options is also in `differences.rs`, a question phase asks in another order is in the position (`there`), one it doesn't have too (`only_here`). A test that lets anything else pass is broken. Found a new one? Add the row, then the name, then the position.

## Speed targets

Set before anything was measured, from a random game's 633 engine questions, of which about 120 reach a seat, and 0.73 ms for the bare engine. One thread, `aky-play check speed --games 4000`, random players, median of three runs:

| Part | Package | Target |
|---|---|---|
| settle and list options | W3 | 3 us per question asked |
| read the view | W1 | 3 us |
| ids, observation, sparse ids, rows | W2 | 4 us |
| a whole random game without a floor, inputs written | W4 | 2.5 ms |
| the floor, with look-ahead | W5, W6 | no target: report microseconds per decision and the share of the look-ahead |

Missing a target is no reason to leave something out: report the number and where the time goes.

## Work packages

Each can start now: the others' parts are stubs with fixed signatures. If you must change a signature others use, tell them first. A package is finished when its tests pass (those marked `#[ignore = "Wn"]` lose the mark, or keep it only because they need data) and someone else has checked it.

**W1 Reader**: `cards.rs`, `from_aky.rs`, `Position::phase_start`, `phase_play` in `support.rs`, `tests/positions.json`
- Read: inputs 2, 3, 4.1; engine-state 2, 3; combat 5; patches 1, 2, 4.
- Accepted: `tests/reader.rs`: every position equal field by field in both engines but for the differences it names, nothing hidden in a view. Where a position is wrong on phase, correct the position, not the comparison. Ability numbers equal phase's for every FDN card.
- **State: written and checked, its acceptance tests pass.** `both_engines_give_the_same_view` (92 positions with a phase side, with the layer's own names and options) and `a_view_holds_nothing_hidden` too, since W3. What passed before without the layer:
  - `tests/reader.rs`: phase asks what each of the 74 positions with a phase side says; all 74 views are equal (`the_reader_alone_sees_what_phase_shows`). There the question's name, the options, the mulligans and `ask.before` come from phase, so those four are proved by `both_engines_give_the_same_view`. `the_reader_alone_sees_nothing_hidden`: 380 worlds from `Engine::deal`, no view changed (few have hidden cards, so the hand changed in 14 only; the boards below are the strong test).
  - `tests/tables.rs`: 285 cards equal in play, hand, graveyard and exile; 228 abilities have phase's number. One card is named as different: Quilled Greatwurm's `usable_there`.
  - `tests/boards.rs`: 3,000 crowded boards of random cards, at the main phase, attack, block and after: no difference. 4,000 boards on which seat 0 casts its hand: 27,600 views at 21 kinds of question, no difference; a world dealt at each, 20,559 with another hand, and no view changed. By default each does 300 boards. 2,513 of the 4,000 came to their end; the others stopped where the engines ask different things, counted by reason in the output.
  - `tests/reading.rs`: 200 random whole games, 27,207 questions, no fault. 2.9 us a view (target 3), and 0.5 us for `shown`, on a busy Mac.
  - `tests/games.rs` (from the check): random crowded boards played on over many turns, both seats, the same moves in both engines, views compared at every question both ask; also from the positions of a file (`FILE`). With the engine of 2026-12-23 (a238c266): 27,000 games, 1,140,266 views, no fault of the reader. Five games differed by faults of our engine (seeds 44612, 60332, 61776, 64499, 83846); on the merged engine they are alike. By default 300 games, which pass. What the rules of the two engines make different is named one by one in `known` (`tests/walk/both.rs`) and counted; the names of what the merged engine has mended are gone, the one left is a copy of a copy (`engine-requests.md` 12).
  - `GAME=number` (games) and `SPELL=number` (boards) tell one of them, `SHOW=name` (reader) prints a position's two views. The tests with many games take as many threads as `RUST_TEST_THREADS` says.
- What the comparison of boards leaves out, each counted in its output: which of several mana sources a cost taps (14% of the views: the engine doesn't follow phase's order yet), a Treasure spent in one engine only, the order of a library after a shuffle, one player able to respond in only one engine, two cards of one name to cast. Three boards of 4,000 differ by rules: phase brings creatures in untapped under Authority of the Consuls when they come from its player's own graveyard, and keeps Embercleave's bonus on a creature that gained protection from red; Antikythera mills Progenitus one card at a time (accepted).
- For W3: the engine asks for Flamewake Phoenix's {R} even if it can't be paid, phase doesn't; the engine always asks how an attacker with several blockers splits its damage, phase only where there is a choice.

**W2 Encoder**: `from_phase.rs`, `encode.rs`, `answers.rs`, `heuristic.rs`, `steps.rs`
- Read: inputs 4 to 8; combat 2 to 4, 6.4. Needs no Antikythera.
- Accepted: `tests/encoder.rs` with its golden file; `aky-play check encoder --games 2000`, once more with `MTG_COMBAT_OBS=1`: no byte, id or row differs from phase's in modes STEPS and FLOOR, with `Decision::like_phase` on. Off, as in games, rows differ only where a number equals the id of a card the option names; the check counts them. Decisions a view can't hold are counted by kind, and only kinds in `check::EXPECTED` may come.
- **State: written and checked.** 15,000 more games of phase with random changes to their positions (`bend.rs`), FDN and DSK: 1.6 million decisions, no difference. The 4 us of the speed table still wait for a quiet computer.

**W3 Layer**: `layer.rs`, `eng.rs`
- Read: engine-decisions 3 to 11; combat 4.5, 6; patches.
- Read also: the rules team's `notes/rules/engine-api-changes.md`; not all of it is in our branch yet.
- Accepted: `tests/layer.rs` with the cases listed at its end; 1,000 random games with `Counts::unknown` empty and every move accepted; questions per game and kind as in engine-decisions 12, or explained. Verify with a full table (position "the cheap way for a full table") as what the engine asks for Blasphemous Edict's cheap way: the notes don't say.
- **State: written.** The two cases that waited for the engine came with its merge of 2026-12-23 (a238c266): a search for "a card" always finds one, and who can't pay Flamewake Phoenix's {R} isn't asked.
  - Random games, every move accepted, no question unknown, options sorted and none twice, a look-ahead copy with the same moves at every seventh question: 1,000 with decks half of people's, half of any 24 cards of the format, and 3,000 with people's decks alone. The first 3,000 found one card outside the table (Sun-Blessed Healer returning an Aura), so what an entering Aura is attached to is now told by the effect, not by the card.
  - Questions a game, people's decks (notes, 12, in brackets; theirs count forced ones too): turns 27.4 (26.3), engine steps 662 (633), of them silent 36 and forced 501, asked 125. Surveil 1.11 (1.04), effect discards with "unless" and revealed 1.87 (1.46), to hand size 0.51 (0.57), searches 1.13 (0.78), you may 0.72 (0.69), top or bottom 0.28 (0.23), X 0.07 (0.16), modes 0.62 (0.92: one mode possible is forced), targets 9.9 (11.9: one target is forced). OrderTriggers 2.1 (0.91) is one game with a thousand copies of a token; mulligans 6.0 because these players take them half the time, and bottom one card at a time.
  - Attacks and blocks put right as on phase: `tests/declare.rs`, 1,500 boards of creatures that must attack or block, can't alone, need two or three blockers or cost mana: 45,816 attacks (9,987 not legal as wished) and 15,408 blocks (1,045), all as phase makes them. It found three faults, mended: a creature that must attack kept the planeswalker it was sent at, ties among blocks went by the engine's order, and more blocks than needed on large boards. Who is asked is the same too, but for blocks beside a creature that must block (98 boards; a row in ENGINE_SWITCH.md).
  - Ready for the rules branch: which counter pays, which flashback cost and X above 30 have names or a limit, tested on questions made by hand.
  - Blasphemous Edict's cheap way: the engine lists two ways to cast; asked after the card as OptionalCostChoice, 0 the cheap one, then each player sacrifices one at a time.
  - Vehicles and stations, not in FDN: tested with one card each. Liliana's last ability has a test of its own. By code alone, never asked by this engine yet: which creature's counters pay for Quilled Greatwurm, the order of Etali's casts and of cards kept on top (these come with the rules branch), and every kind the notes never saw. Muldrotha's slots: names tested by hand only.
  - Speed before the merge, computer busy (load 31): 13.4 us for settle and list per question asked, **target 3 missed**. A question asked takes 4.6 steps of the engine, and nearly all of it is those; listing and naming is about a tenth. `take` 5.5 us, one step.
  - One game in 1,000 grows to thousands of tokens and takes minutes (seed 230 of the test: 14,432 steps). The time is the engine's; games need their limit.
- Found by `check sound` and mended (W4, 23:20): an Aura that comes back when "exile ... until this leaves" ends (Cathar Commando destroys Banishing Light) is recognised by the link between the two (`asks::comes_back`), whatever ends it. phase asks the same with the Aura on the battlefield already: difference `AuraEntering`, three positions.
- The same way: a cost of several permanents of an ability ("tap ten untapped Elves", Lathril) is `PayCost` for each of them, not only the first (`asks::pays_several`; twice in 20,000 games).
- `Memory::doing` is new: the play last made, until the next priority; it says whose cost a question in the middle of paying is for.
- **Checked by a second agent, 2026-12-23.** `tests/deeds.rs` is an oracle of its own: at every question of random games it holds the options against the engine's full list, takes one of them and compares the state before and after with what `act` said, looks at everything answered in silence, and asks the same in a dealt world. It fails with what it finds; `KNOWN` lists the three sentences of cards it can't see in the state. FDN and DSK decks are clean but for one question the engine doesn't foresee (engine request 15, one DSK card). With `DECKS=pool` (any of the 27,000 cards) it still reports questions without a name in the table and effects it can't follow itself: a place to look for faults, not a test to pass.
- What changed by it, each with a test in `tests/layer.rs`: an attack whose creatures have all died is no empty one; types left out are counted also where nothing is asked; a face-down creature keeps its number in a dealt world (`Layer::dealt`); two creatures that can do nothing alone are asked for; a copy that keeps a target that is no more says `Target(None)`; a creature type is chosen among those of the player it is chosen for; DSK's cards are in the table. For decks of any cards: card names, two land faces, abilities given to a card in the hand, equal cards found.

**W4 Game and program**: `game.rs`, `check.rs`, `bin/aky-play.rs`
- Read: play.md; engine-state 5 to 7; tooling 1.
- Accepted: `tests/game.rs`; `check leaks` (it must also prove that hidden cards changed), `check replay` (selfplay's `replay-check` compares scores only), `check sound --games 100000`; `check speed`; a short `ppo.py` run with `aky-play`; `stats` readable by `run_analyze.py` and `game_length_check.py`; an old net (mode 4) loads and plays.
- **State: written, its tests pass.** 100,000 games on the engine before the merge and 25,000 on the merged one: no question unknown, no move refused, no crash. Known and harmless: a spell Etali was to cast for free that has no target any more is taken back and counted (once in 10,000 to 50,000 games; `engine-requests.md` 14). Results: the experiment record, "Game and program" and "The player put together".
- `check games --a X --b Y --engine aky|phase` lays the same players in both engines side by side. Read it with two things in mind: phase counts a cast when it begins, so `random` players, who take casts back, seem to cast more (`quick_not_taken_back` is the number to compare); and phase asks who starts (`a_starts`).
- `check show --seed N --a X --b Y` prints a game in words; `check sound` names a failed game's number and players, and where the first unknown question came up.
- `check sound` fails for an option without an id only while a place is free. On boards with more than 63 targets options have no place, on phase neither: counted (`unnamed`, `games_unnamed`), noted in the game, no fault. Limits met are counted too, and are a fault from one game in 100. `leaks` and `replay` go by the same rule.
- A search throws its worlds away, notes and all. What goes wrong in one (a panic, a limit, a refused move, trouble of the floor, an unknown question) is told in the closing note "worlds" of the game it was dealt from. The game itself isn't cut off by it: `model_tests.cut_off` doesn't count it.
- `check sound` must be clean. Run Away Together, once cast without two legal targets, is only offered with them on the merged engine.

**W5 Look-ahead**: `floor/lookahead.rs`
- Read: floor 0, 2, 3, 8.2 to 8.6, 8.8, 8.10, 8.11.
- Accepted: `tests/floor.rs` with a position for each effect of floor 3.3 and 3.4 and each trap of floor 0; outcomes equal phase's on the positions of `check floors`, or explained.
- **State: written, its tests pass (11 with the random boards of `tests/floor.rs`, 56 positions in `tests/floor.json`).** Numbers and what differs from phase: the experiment record, "Look-ahead".
- What is a fact: `nothing` (every line read to its end, none does anything) and a win with `Ahead::wins_surely` (nothing hidden, no coin). An option not read to its end is `complete: false` and says neither. No outcome at all (None): no line came to its end within the budget; then there is no fact and no hint. That is rare and only on crowded boards.
- Counted as one question: cards picked one by one for a discard, a sacrifice or a search, and triggers put in order. Where all cards there are have to go, it is none. Of more than four triggers only the listed order and its reverse are tried, as on phase. Orders of triggers cost no depth.
- "Does nothing" leaves out, as on phase, that the spent card fills my graveyard and that a spell was cast (Tolarian Terror, threshold, Thousand-Year Storm). So it bans only if `Ahead::of_use` says no: nothing spent and nothing happened that a card I may know of cares about (`floor/spent.rs`, from the compiled rules and their words), no mana moved, no coin; else it advises against. Rows in ENGINE_SWITCH.md; `check rules` and `check floors` allow it by this reason alone (`against::certain`, counted).
- The random boards (`random_boards_come_out_alike`): both engines play on, each option's outcome is compared at every priority and question. `FROM=0 BOARDS=100` which boards, `BOARD=2070` one of them with all it asks, `CHANGES=1` what each engine changed for an option that differs, `MORE=20000` the second larger budget. `tests/pair/mod.rs`, `explained`, names each known difference; an option neither alike nor named fails the test, unless the budget cut it short on one side: those are listed.

**W6 Rules, sure losses, puzzles**: `floor/mod.rs`, `floor/rules.rs`, `floor/numbers.rs`, `floor/doom.rs`, `floor/against.rs`, `floor/truth.rs`, `puzzle.rs`, `words.rs`
- **A ban or a forced play is certain; everything else is a hint** (the user's rule). `check truth --games N --bare N --crowded N --wild N` plays every one out: wins in 12 other worlds, attacks against all blocks, losses in 60 tries to live, and what does nothing by the engine's whole state before and after. `bare` are boards of creatures alone, `wild` of any of the engine's 27,000 cards. It must find none false; `tests/truth.rs` does a small part and holds each position in which one was.
- Read: floor 1, 4 to 7, 8.1, 8.7, 8.9; combat 7.
- Accepted: `tests/rules.rs` and `check rules` (phase's floor and ours on phase's games); `tests/doom.rs`; `tests/puzzles.rs`: each puzzle that phase solves in three of three runs (`tests/puzzles-phase.json`) is solved here in three of three, but for the exceptions named there; `check floors`: facts and advice equal phase's, or explained.
- **State: written and checked, its tests pass.** All 100 floor, flash, easy, medium, hard and open puzzles come out at least as on phase; `check floors` is alike on 149 positions (93 of `positions.json`, 56 of `floor.json`); `check rules` on 54,540 decisions, no difference but those that ENGINE_SWITCH.md names. `VERDICTS=N` with `tests/games.rs`: both floors, each with its own look-ahead, at one question of N in games played in both engines at once; a difference has to have a known reason (`pair::explained`).

How they come together: W1 and W3 give views of positions; with W2 their inputs; then W4 plays `random` and `heuristic` (mode STEPS, no floor); W5 and W6 add mode FLOOR.

## Differences a user of phase will notice

- A cast can't be taken back. Puzzle F15, which asked for just that, was taken out of `mtg/puzzles/floor.json` (the user, 2026-12-22); the other puzzles keep their names.
- Decks with a card the engine lacks are left out, and the program says which cards (`game::decks`). To compare with `mtg-play` deal by deal, first make a deck file without them: `aky-play decks IN OUT`.
- The order of a cast's questions is the engine's: kicker and extra costs before targets. The net was trained with phase's order; its inputs at these questions are the same but for the order.
- Seats in modes 0, 2 and 3 (phase's list, phase's planner, phase's AI) are refused with an explanation. `bot:heuristic` and `random` are asked one creature at a time here, but choose whole attacks and blocks from phase's list in `mtg-play`: don't compare those two between the programs without allowing for that.
- `MTG_FLOOR_QUICK`, `MTG_FLOOR_RESPONSES`, `MTG_CHECK_TARGETS`, `MTG_MAX_GAME_SECS` and `MTG_MAX_THINKING_SECS` are ignored (the program says so). `MTG_GUESS_DECKS` and `MTG_CARDS_DIR` stop the program.

## What a program is built from

`aky-play built` prints it (also `spec`, under `sources`; phase's programs do the same): for the engine, phase and this repository the folder, the commit, the files edited since, and a hash of the sources' content. `build.rs` compiles it in, with `mtg/built_from.rs`. The run tools compare it with the checkouts: they start a run, help another computer or accept a switch only with a program built from what lies there. So after an edit, build before you start a run. A source folder that is new to the program (another crate, a data file that is compiled in) must be added to the list in `build.rs`.

## Build

From `mtg/`:

```
cargo build --release -p mtg-aky     # target.nosync/release/aky-play
cargo build --release -p mtg-ai      # mtg-play and the others, as before
```

- The engine is `mtg/antikythera-layer.nosync`, our branch `tzgolk/layer` (not in this repository). When it is merged, change the two paths in `mtg/Cargo.toml` to `antikythera.nosync`. The stand-alone timing program in the experiment record names the folder too.
- **Profile.** The engine gets one codegen unit of its own in our release profile (`[profile.release.package.antikythera-core]`). One thread, 4,000 random FDN games, median of three runs, all games the same:

  | Build | ms a game | against its own workspace |
  |---|---|---|
  | its own workspace (thin LTO, one unit) | 0.70 | 1 |
  | ours, one unit for the engine (chosen) | 0.73 | 1.04 |
  | ours, 32 units as everything else | 0.79 | 1.13 |

  phase's build is untouched: for `-p mtg-ai` its features and flags are what they were.
- `-p mtg-aky` compiles phase a second time (once, about 8 minutes): the engine asks `serde` and `smallvec` for more features than phase does, and Cargo keeps both builds.
- To time a build: `aky-play speed data.nosync/human/fdn-decks.jsonl 4000 1 7`, against `experiments/2026-12-22-mtg-engine-switch/code/architect/standalone`. The hashes must agree.

## Tests

```
cargo test --release -p mtg-aky           # what needs no data, the positions on the bare engine too

export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl
export MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
cargo test --release -p mtg-aky --no-fail-fast -- --include-ignored    # everything, about 6 minutes with three threads; first `check golden`, below

# one by one, with more games:
GAMES=3000 FROM=0 DECKS=human cargo test --release -p mtg-aky --test deeds -- options --nocapture   # DECKS=two, any, pool; BOARDS=1; GAME=number STEPS=1: one of them, told
cargo test --release -p mtg-aky --test reader -- --include-ignored
cargo test --release -p mtg-aky --test tables --test reading -- --include-ignored
cargo test --release -p mtg-aky --test layer                 # 1,000 random games; MTG_GAMES, MTG_HUMAN_ONLY
BOARDS=1500 cargo test --release -p mtg-aky --test declare -- --include-ignored --nocapture
BOARDS=4000 cargo test --release -p mtg-aky --test boards -- --include-ignored --nocapture
target.nosync/release/aky-play check golden --games 400         # makes tests/golden/encoder.jsonl, which isn't in git
cargo test --release -p mtg-aky --test encoder -- --include-ignored
target.nosync/release/aky-play check encoder --games 2000      # the large runs: see check.rs
cargo test --release -p mtg-aky --test rules --test puzzles --test doom -- --include-ignored
GAMES=3000 FROM=90000 cargo test --release -p mtg-aky --test games -- --include-ignored --nocapture   # GAME=number: one of them
BOARDS=100 cargo test --release -p mtg-aky --test floor -- --include-ignored --nocapture   # FROM=, BOARD=, CHANGES=1: see W5
target.nosync/release/aky-play check rules --games 1000        # --boards 6000: crowded boards; --net net:PATH^4: a net plays
```

After a change in `mtg-ai`, `mtg-room` or `selfplay`, show that `mtg-play` plays the same games: run `experiments/2026-12-22-mtg-engine-switch/code/architect/arenas.sh PROGRAM DIR 1` with the program from before and after. Spec (but for its `sources`), entities, results and logs must be equal byte for byte. The `stats` files may differ in the order of the floor's reasons.

## Asked of the engine

`mtg/data.nosync/engines/notes/engine-requests.md`. The one that matters: `Engine::deal` must build a world from what the seat knows and the seed alone (unknown cards put in an order of their own before the shuffle), or the choice of world tells something of the true cards. `tests/layer.rs` has the test.

## Changed since the first skeleton

For whoever read it before 2026-12-22, 17:00:

- `act.rs`: new `Crew`, `Station`, `Saddle`, `FaceDown`, `AdventureFace`, `ModalFace`, `AlternativeCast`, `CastVariant`; one `Cast` per card.
- `view.rs`: `order` holds each seat's creatures (`creature_order`, called once by each reader); `View::faults` checks a view by itself; masks are lists of bits in JSON.
- `layer.rs`: the layer keeps its options (`options()` gives a slice) and the numbers of its cards (`Layer::id`, `object`, `Numbers`); `declare`, `complete`, `declare_nothing`; `Counts` has `attackers`, `blockers`, `repaired`, `cut`.
- `encode.rs`: `Decision::unnamed`, `like_phase`, `judged`; sparse ids in a fixed order. `answers::answer` takes `like_phase`.
- `cards.rs`: `AbilityInfo` tells mana abilities apart in three ways.
- `from_aky::view(layer, deck)`; `from_phase::act` returns a `Result`.
- `floor::Scene` has no list of options: the layer has it.
- `game.rs`: `reread`, `guarded`, `determinize` that may find no world. `check.rs`: `leaks`, `replay`, `Leaks`, `EXPECTED`.
- `support.rs`: `Position` and `Do` can say much more; `Inputs`, `Golden` with advice, strikes, kind and the critic's sparse ids.
- `layer.rs`: a look-ahead copy (`look_ahead`) stops at every priority, silent ones too: doom and the look-ahead end at the first one with an empty stack. `Layer::listing` makes a copy of it that lists its options, for a view of a block met on the way.
- `floor/rules.rs`: `decide(view, step, &mut dyn Ahead)` holds the rules, `Ahead` is what they ask of the future; `floor/against.rs` runs them on phase's games with phase's own look-aheads. `doom::doomed` deals its other worlds itself, only when it needs them.
- `floor/rules.rs`: a panic in one look-ahead costs that answer alone (`caught`), as on phase; it is counted in `Trouble` as before. `check rules` plays without a floor in the game, or the plays it forces would go by unseen. `check floors`: options that one side has alone are a difference.
- `game.rs`: `verdict_noting`, the verdict and what went wrong. `from_phase.rs`: `asked`, the decision behind `position`.
- `from_aky::read(layer, waiting, options, deck)`: the reader without the layer's question, for tests. `view` calls it.
- `cards.rs`: `AbilityInfo` has `listed`, `color`, `exiles_first`, `rule_not_on_token`; `CardInfo` has `rule`, `mana_value`, `counted`. `Cards::deck` refuses a deck with a card whose power is counted in a way the reader doesn't know (none in FDN: `no_card_is_beyond_the_reader`).
- `view.rs`: `Declare::needs` is sorted by id. A source on the stack that the seat may not see is `source: None` and "Hidden Card".
- `differences.rs`: `Entering` (Banner of Kinship) and `TriggersBelow` (both players' triggers at once). `Act::each_id` is public. `support::diff` names the cards that only one view has.
- `mtg-ai`: `floor::{wins_anyway, castable_after, can_answer, by_numbers, idle_step}`, `Outcome::harmful` are public; `PlayGame::world`.
- `floor/rules.rs`: `Ahead::wins_surely`, a win that hangs on nothing hidden and no coin; only that forces a play. `floor/lookahead.rs`: `explore_within` takes budget and responses, for tests.
- `floor/rules.rs`: `Ahead::of_use`, whether something I may know of could use what an option spends: then "does nothing" advises against it and bans nothing (`floor/spent.rs`). `Explorer::choose` takes its copy of the game and goes on with it for the last option.
- `layer.rs`: `Status::TooMany`, a game given up because tokens outgrow it (`object_cap`).
