# aky: our play layer on the Antikythera engine

The same inputs, actions, floor and command line as `mtg/ai` has on phase, so that a net trained here plays there and the other way round.

- Why, and every deliberate difference: `mtg/ENGINE_SWITCH.md`. It is decided and wins over everything else.
- What each byte means and where the engines differ: the reading notes in `mtg/data.nosync/engines/notes/` (not in git): `inputs.md`, `engine-decisions.md`, `engine-state.md`, `combat.md`, `floor.md`, `tooling.md`, `patches.md`. Sections marked CORRECTED win over older text.

**State (2026-12-22): a skeleton.** Types, signatures and contracts are real; bodies are `todo!("Wn")`, where Wn is the work package that fills them.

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
| `eng.rs` | the one door to our patches of the engine; ends in `missing(..)` until they are in the checkout | W3 |
| `cards.rs` | tables per card and ability, made at the start | W1 |
| `from_aky.rs` | engine to `View` | W1 |
| `support.rs` | positions for tests in both engines, golden lines, `diff` of views | W1 |
| `from_phase.rs` | phase to `View`, for tests only | W2 |
| `encode.rs`, `answers.rs`, `heuristic.rs`, `steps.rs` | `View` to bytes, ids, rows; combat one creature at a time | W2 |
| `layer.rs` | which engine questions reach the seat, options and moves, silent and forced ones | W3 |
| `game.rs`, `check.rs`, `bin/aky-play.rs` | the game, large checks, the program | W4 |
| `floor/lookahead.rs` | playing an option out in dealt worlds | W5 |
| `floor/mod.rs`, `floor/rules.rs`, `floor/doom.rs`, `puzzle.rs`, `words.rs` | the floor's rules, sure losses, puzzles, options in words | W6 |
| `speed.rs` | random games on the bare engine, to time builds | done |

## Contracts

1. **`View` is the border.** Encoder, heuristic, combat steps, answers and `floor/rules.rs` see no type of Antikythera. A view says what *phase* would show (top of `view.rs`), and both readers must give equal views for equal positions. A field that turns out to be missing goes into `view.rs`, described in phase's terms, and into both readers, in one commit.
2. **Seats are absolute** (0 and 1); `view.me` is the seat asked. **`Id` is a card's serial**: only order and equality mean anything. Creatures are ordered by `View::creatures`, options by `Act`'s own order.
3. **Options are legal and complete.** In `Opt { act, mv }`, `act` says what the option is and `mv` takes it. Moves hold at the same question of every world dealt from the game.
4. **Read from `eng::shown`, step the engine.** At a question asked while something resolves, the engine's own state is the one from before it.
5. **No silent fallback.** What can't happen is counted and reported: `layer::Counts` (`unknown`, `repaired`), `floor::Trouble`, `eng::Unforeseen`, `Decision::unnamed`. `AkyGame::closing_notes` writes them. A clean game writes nothing. A game that is stopped instead of ended (a cap, a panic, stuck) writes exactly one note whose `kind` is its `end`: `mtg/tools/model_tests.py` counts these as cut off, so a new kind of end belongs in its `CUT` too, unless it ends in `_cap`.
6. **Only counts limit anything**, never seconds. Everything random comes from the game's seed through `speed::mix`.
7. **Nothing hidden leaks.** The true hidden cards are touched in two places: the engine's own steps, and `View::opp_hand` for the critic. The floor looks ahead only in worlds from `Layer::deal`.
8. **Speed.** Per decision: no strings, no hash maps, no `describe`, no lock on `names`; one pass over the battlefield per reading.
9. **Shared maths stays shared.** Need more of it? Make it `pub` or generic in `mtg-ai` and show that `mtg-play` still plays the same games (last section). Shared now:
   - `mtg_ai::combat`: `Prompt`, `Declaration`, `Fighter`, `fight`, `least_through`, `encode_fights`, `split_facts`, `target_facts`, `other_kills`
   - `mtg_ai::floor`: `Why`, `Verdict`, `Effect`, `Outcome`, `keeps`, `combat_step`, `lethal_from`, `pick`
   - `mtg_ai::answers`: `mark`, `places`, `add`; `mtg_ai::play`: sizes, places, `spec`

## Work packages

Each can start now: the others' parts are stubs with fixed signatures. If you must change a signature others use, tell them first. A package is finished when its tests pass (those marked `#[ignore = "Wn"]` lose the mark, or keep it only because they need data) and someone else has checked it.

**W1 Reader**: `cards.rs`, `from_aky.rs`, `support.rs`, `tests/positions.json`
- Read: inputs 2, 3, 4.1; engine-state 2, 3; combat 5; patches 1, 2, 4.
- Accepted: `tests/reader.rs`: every position equal field by field in both engines, nothing hidden in a view. `positions.json` covers every question kind of engine-decisions 10.1. Ability numbers equal phase's for every FDN card (test `ability_numbers`, to write).

**W2 Encoder**: `from_phase.rs`, `encode.rs`, `answers.rs`, `heuristic.rs`, `steps.rs`
- Read: inputs 4 to 8; combat 2 to 4, 6.4. Needs no Antikythera.
- Accepted: `tests/encoder.rs` with its golden file; `aky-play check encoder --games 2000`: no byte, id or row differs from phase's in modes STEPS and FLOOR. Decisions a view can't hold are counted by kind and each kind explained.

**W3 Layer**: `layer.rs`, `eng.rs`
- Read: engine-decisions 3 to 11; combat 4.5, 6; patches.
- Accepted: `tests/layer.rs` with the cases listed at its end; 1,000 random games with `Counts::unknown` empty and every move accepted; questions per game and kind as in engine-decisions 12, or explained.

**W4 Game and program**: `game.rs`, `check.rs`, `bin/aky-play.rs`
- Read: play.md; engine-state 5 to 7; tooling 1.
- Accepted: `tests/game.rs`; `check leaks`, `check replay`, `check sound --games 100000`; a short `ppo.py` run with `aky-play`; `stats` readable by `run_analyze.py` and `game_length_check.py`; an old net (mode 4) loads and plays.

**W5 Look-ahead**: `floor/lookahead.rs`
- Read: floor 0, 2, 3, 8.2 to 8.6, 8.8, 8.10, 8.11.
- Accepted: `tests/floor.rs` with a position for each effect of floor 3.3 and 3.4 and each trap of floor 0; outcomes equal phase's on the positions of `check floors`, or explained.

**W6 Rules, sure losses, puzzles**: `floor/mod.rs`, `floor/rules.rs`, `floor/doom.rs`, `puzzle.rs`, `words.rs`
- Read: floor 1, 4 to 7, 8.1, 8.7, 8.9; combat 7.
- Accepted: `tests/puzzles.rs` with ENGINE_SWITCH.md's numbers, exceptions explained; `check floors`: facts and advice equal phase's, or explained.

How they come together: W1 and W3 give views of positions; with W2 their inputs; then W4 plays `random` and `heuristic` (mode STEPS, no floor); W5 and W6 add mode FLOOR.

## Differences a user of phase will notice

- A cast can't be taken back. Puzzle F15 (`keep:Fleeting Flight`) asks for just that, so it can't pass.
- Two floor puzzles use cards the engine doesn't have yet: F20 (Cruel Tutor) and F23 (Empty City Ruse). Until it does, 28 of the 31 floor puzzles is the most possible. `tests/cards.rs` keeps the list.
- Decks with a card the engine lacks are left out, and the program says which cards (`game::decks`). To compare with `mtg-play` deal by deal, first make a deck file without them: `aky-play decks IN OUT`.
- Seats in modes 0, 2 and 3 (phase's list, phase's planner, phase's AI) are refused with an explanation. `bot:heuristic` and `random` are asked one creature at a time here, but choose whole attacks and blocks from phase's list in `mtg-play`: don't compare those two between the programs without allowing for that.
- `MTG_FLOOR_QUICK` is ignored (the program says so). `MTG_GUESS_DECKS` and `MTG_CARDS_DIR` stop the program.

## What a program is built from

`aky-play built` prints it (also `spec`, under `sources`; phase's programs do the same): for the engine, phase and this repository the folder, the commit, the files edited since, and a hash of the sources' content. `build.rs` compiles it in, with `mtg/built_from.rs`. The run tools compare it with the checkouts: they start a run, help another computer or accept a switch only with a program built from what lies there. So after an edit, build before you start a run. A source folder that is new to the program (another crate, a data file that is compiled in) must be added to the list in `build.rs`.

## Build

From `mtg/`:

```
cargo build --release -p mtg-aky -j 5     # target.nosync/release/aky-play
cargo build --release -p mtg-ai -j 5      # mtg-play and the others, as before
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
cargo test --release -p mtg-aky -j 5      # what needs no data

export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl
export MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
cargo test --release -p mtg-aky -j 5 --test reader -- --include-ignored
target.nosync/release/aky-play check encoder --games 2000      # the large runs: see check.rs
```

After a change in `mtg-ai`, `mtg-room` or `selfplay`, show that `mtg-play` plays the same games: run `experiments/2026-12-22-mtg-engine-switch/code/architect/arenas.sh PROGRAM DIR 1` with the program from before and after. Spec (but for its `sources`), entities, results and logs must be equal byte for byte. The `stats` files may differ in the order of the floor's reasons.
