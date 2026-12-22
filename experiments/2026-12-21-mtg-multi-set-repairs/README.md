---
id: 2026-12-21-mtg-multi-set-repairs
title: Repairs that let a second set start without silent errors
area: mtg
kind: test
status: running
started: 2026-12-21 21:50
ended:
machine: mac
asked_by: agent (the coordinator, after the extensibility study found errors that no log would show)
recorded: live
related: [2026-12-21-mtg-lab-extensibility, 2026-12-21-infra-engine-speedups, 2026-12-21-mtg-play-steps]
---

## Question
The extensibility study (`mtg/research/bridge2/07-extensibility.md`, sections 4 and 7) found places where a run on another set than FDN would go wrong without any message: cards the nets don't recognise, start weights of another set that happen to fit, tools that fall back to FDN, moves that are not offered. Do six repairs do what they should, and do they leave today's nets' FDN games as they are?

## Setup
- **Base:** the main tree at c5bbd6c plus the uncommitted edits of others (`mtg/room/src/cards.rs`, `mtg/room/src/game.rs`). Rust is changed in a copy, `mtg/data.nosync/lab/ext-ws`, and delivered as `mtg/research/bridge2/patches/multi-set-repairs.patch`. Python is changed in the main tree.
- **Old build:** the same sources without the patch, built the same way (`relink.py`), so that only the patch differs.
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

## Results


## Verdict


## Next


## Sources
