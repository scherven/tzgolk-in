---
id: 2026-12-21-mtg-multi-set-repairs
title: Repairs that let a second set start without silent errors
area: mtg
kind: test
status: stopped
started: 2026-12-21 21:50
ended: 2026-12-22 00:29
machine: mac
asked_by: agent (the coordinator, after the extensibility study found errors that no log would show)
recorded: live
related: [2026-12-21-mtg-lab-extensibility, 2026-12-21-infra-engine-speedups, 2026-12-21-mtg-play-steps]
---

## Question
The extensibility study (`mtg/research/bridge2/07-extensibility.md`, sections 4 and 7) found places where a run on another set than FDN would go wrong without any message: cards the nets don't recognise, start weights of another set that happen to fit, tools that fall back to FDN, moves that are not offered. Do six repairs do what they should, and do they leave today's nets' FDN games as they are?

## Setup
- **Rust:** `mtg/research/bridge2/patches/multi-set-repairs.patch`, against the main tree at 639e6a2 (engine: phase b0bbee8ebc). Written in a copy, `mtg/data.nosync/lab/ext-ws`; `make_patch.py` there merges it with whatever the main tree holds and writes the patch again.
- **Python:** committed in the main tree: 4c2e445 (start weights), 13bf9c0 (trainctl), ee8d9a2 (paths, deck shapes, scorer), 34dff9e (`--set` in the tools), and the commit of this record.
- **Old build:** the main tree without the patch, built the same way, so that only the patch differs.
- **Checks:** `code/check_repairs.py` (rules 1 to 5; its header has the build steps and the unit tests), `code/check_tools.py` (rule 6, with stand-in binaries, a stub for torch and no server). Small ones that need no build: `code/stub_game.py` (the start-weight comparison), `code/stub_trainctl.py` (which set a run plays), `code/try_compare.py` (does check_repairs tell a repair from any other change), `code/before_on_stored_games.py` (how often the errors occur).
- **Nets:** c08 (`runs/bridge-play/nets/i01960`, mode 0) and `lab/nets/steps-start` (mode 1); on DSK and KTK carried copies (`mtg/tools/net_to_set.py`).
- **Threads:** two at most.

The repairs:
1. `vocab.rs`: a card listed as "A // B" is also found as "A" and as "B".
2. `ppo.py` (and the tools that write start states): a state file names its game; `--init`, `--reset-from` and `--shape` refuse another game's weights. A net carried with `net_to_set.py` names its new set and passes.
3. `play.rs`: the card behind "unlock a door", "turn face up", crew, saddle and station; the owner's own face-down cards by name in the inputs.
4. Surveil and scry: every ordered set to keep with 2 or 3 cards, every set with 4, beyond that phase's list plus the set its own AI wants. Offered to seats in combat mode 1 only, with the heuristic's score.
5. `scorer_fit.py`: the allowed deck shapes come from our own decks inside fixed limits, not from the 17Lands deck model.
6. `trainctl.py` fails instead of falling back to FDN; `--set` in `bridge.py`, `scorer_gen.py`, `scorer_fit.py`, `draft_eval.py` and `phase0.py` (default FDN), with one rule for file paths.

## Decision rule
Written 2026-12-21 21:57, before any repair was built. Each repair stands alone: one that fails its check is mended or left out, and that is said here.

1. **Names.** `spec` and `entities` of FDN, DSK and KTK are the same bytes as from the old build (no card id moves). On DSK no card with a known name reaches a net as "unknown" (before: 0.96% of cards drawn).
2. **Start weights.** Every one of these is right: a new state names its game; a net or state of another game stops the run before it writes a config; the same net carried to the game starts; a state without a name is traced through its folder, the net beside it or the state it came from, and otherwise stops with a message that says how to name it; a run saved before the change resumes.
3. **Hidden cards.** For all five actions the option carries its card's id. The owner's inputs name its face-down card; the opponent's inputs are the same bytes whichever card it is.
4. **Surveil and scry.** Mode 0: c08's FDN records are the same bytes as the old build's (`engine_ab.py same`, 200 games). Mode 1: in every game the records are the same up to the first surveil or scry decision. KTK: 50 rooms with phase's own AI and no game stuck at a surveil (before: 516 of 7,200 games).
5. **Deck shapes.** `scorer_fit.py` runs without the 17Lands files, and its held-out log loss is unchanged. Decks built from the same pools with the new limits must not lose to those built with the old ones: over at least 2,000 games between the two, played by c08, the lower end of the 95% interval stays above 0.47. If it does not, the limits go back to the old numbers as fixed limits.
6. **Tools.** With `--set FDN` or without it every tool builds the same commands and environment as before. With `--set DSK` none names an FDN file, and a missing file stops the tool with the command that makes it.

Amended 2026-12-21 22:48, before any Rust was compiled and before any check had a result:
- Rule 3: the inputs needed no change. I had claimed that a face-down card is unknown to its own player's net. That is wrong (see Results). The test of it stays.
- Rule 4, beyond 4 cards: seats in mode 1 get every set of half the cards for 5 to 7 cards, and the better half from 8 on. phase's own AI gets every half of a surveil, since it always keeps half. Its list is recorded as before, so old room files still replay.
- Rule 1 also covers an error found while building: on DSK the inputs must deduce a library of the right size at 97% of the decisions or more (before: 91%).
- Two guards were added: a deck model with weights for fewer than half of the set's cards is refused, and `mtg --format` overrides MTG_FORMAT.

## Results
**State 2026-12-21 22:50: everything is written, nothing in Rust has been compiled, and no check with games or training has run.** The Mac had no memory to spare; the coordinator says when and where to compile.

What is known so far:

| Rule | Checked | Still to run |
|---|---|---|
| 1 names | - | `check_repairs.py names play`, unit tests |
| 2 start weights | the comparison itself, with a stub for torch: 13 of 13 cases right | `check_repairs.py starts` |
| 3 actions and face-down cards | - | unit tests |
| 4 surveil and scry | - | `check_repairs.py play rooms`, unit tests |
| 5 deck shapes | new range from 35,200 of our own decks: creatures 11-20, cheap 5-14, expensive 0-8, lands 16-18, spells 22-24 (copied from human decks before: 10-19, 6-15, 0-7, 16-17, 23-25) | `check_repairs.py shapes` |
| 6 tools | trainctl names the right set for 8 of 8 made-up run folders and all 22 stored MTG runs; every tool compiles and answers `--help` | `check_tools.py` |

`check_repairs.py` as a whole has never run. Only its comparison was tried, on stored games of the old build: one build against itself is equal in 100 of 100 games on each set in both modes, and 8 of 8 changes made by hand get the right name.

**How bad it was, on stored games of the old build** (`results/before-on-stored-games.json`; 600 self-play games per set, no new games):

| Set | Cards in the player's own hand unknown to the net | Decisions where the deduced library is wrong |
|---|---|---|
| DSK | 1.21% ±0.26 | **9.0% ±1.6** |
| KTK | 0 | 0.0% (one game of 600) |
| FDN | 0 | 1.6% ±0.6, all with Witness Protection in play, which changes a creature's name |

- **The library is new.** The inputs list the cards that must still be in the player's library: the deck list minus the cards seen elsewhere. That went by name. A deck lists "Unholy Annex // Ritual Chamber" and in play the card is "Unholy Annex", so a drawn Room stayed in the library. It goes by card id now.
- **My report was wrong about face-down cards.** phase shows a player the name of their own face-down cards, and the net gets it. On stored KTK games 10 cards in play per 100 decisions have no name on the player's own side (tokens count too) and 35 on the opponent's (73,401 decisions). The 1.3% in the report came from room files, which leave the name empty. Only the card on the *action* was missing.
- **Found and left alone: the card table holds only the front half's rules of a two-part card.** The code means to add both, but `CardDatabase::get_by_name` finds nothing in a database loaded from the export file. In the stored DSK table "Unholy Annex // Ritual Chamber" has the Annex's text only. It concerns 23 DSK cards and no FDN or KTK card. The repair is two lines in `card_faces_json` (`mtg/room/src/vocab.rs`). It changes every net's view of DSK, so it should go in with the new text encoder, before the first DSK training and after the student tests.

**A mistake of mine: 320 real games were played at 22:08.** The first version of `check_tools.py` used the real tree with stand-in binaries on the command line. `phase0.py` didn't pass its `--play-bin` on to `ablate.py`, so that step ran the real `mtg-play7`: 16 finished arenas of 20 games and part of a 17th, c08 against itself, 2 threads, about 90 seconds. I stopped my own processes by their ids. No run folder had changed, and the results were deleted unused. `phase0.py` now passes the option on, and the check works in a temporary copy of the tools that holds no real binary. It has not been run since.

## Verdict
None yet: no rule has been decided. Two things are certain without a build: the deduced library is wrong at 9.0% ±1.6 of the decisions on DSK today, and a net's own face-down cards were never unknown to it.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. A second set waits until play is solid. The patch is written, not compiled.

**To run, in this order** (2 threads at most, and only when the coordinator says so):
1. Build the main tree as OLD, apply the patch, build NEW, run the unit tests. Commands: header of `code/check_repairs.py`. If the main tree has changed by then, `make_patch.py` merges it first.
2. `check_repairs.py names play` (26 min). They decide whether today's FDN nets keep their game. If they don't, nothing gets merged.
3. `check_repairs.py starts` (10 min) and `check_tools.py` (a few minutes, no games).
4. `check_repairs.py rooms` (over an hour, games of phase's AI) and `check_repairs.py shapes` (40 min).

Names, play, rooms and the unit tests can run on the PC with `--data` and the folder that `engine_check.py --pack` makes. Starts needs torch. Shapes needs the label games in `mtg/data.nosync/bridge/gen`, which are on the Mac.

**Left out:**
- The rules text of the second half of two-part cards (above): with the new text encoder.
- "Choose a room's door" and rarer actions still name no card: equip, foretell, casting for free, the legend rule. FDN has 1.7 ±1.1 actions without a card per 100 games.
- Study tools that still know FDN only: `draft_ab.py`, `draft_real_games.py`, `scorer_models.py`, `scorer_judge.py`, `scorer_bodies.py`, `scorer_data.py`, `greedy_build.py`, `pod_cell.py`, `bridge_final.py`.
- A cube is known by its name only. Two card lists under one name look like the same game to every guard here.
- `bridge.py` still needs a trained drafter to start from on a new set.

## Sources
- Written live by the agent that did the work (session c33f5133). The stored games: `mtg/data.nosync/lab/perfws/ab/same` (old build, seeds 1 to 3, both modes).
- The errors were first described in `mtg/research/bridge2/07-extensibility.md`, sections 1, 4 and 8, which was corrected with this record.
