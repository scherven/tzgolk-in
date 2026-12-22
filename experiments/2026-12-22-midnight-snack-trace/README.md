---
id: 2026-12-22-midnight-snack-trace
title: "Midnight Snack: why the engine offers a move it refuses"
area: mtg
kind: probe
status: done
started: 2026-12-22
ended: 2026-12-22
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-phase-merge-and-card-fixes, 2026-12-21-mtg-ori-check]
---

## Question
In the FDN play check, one game of 600 had 72 refused Midnight Snack activations, and a test couldn't reproduce it. What causes it? The user: "Trace midnight snack."

## Setup
- Engine: `tzgolk/base` 14c2535128, `mtg/target.nosync/release/room` built from it.
- Input: `mtg/data.nosync/ori-check/rooms-fix/set-FDN.jsonl`, room 42, game seed 4849708079694450820.
- Command: `room probe set-FDN.jsonl --seed 4849708079694450820 --room 42` (replays the game to its first refusal and tries every candidate on a copy).
- Control: the same ability in other games of the file, where the opponent has no Crystal Barricade (`code/control-no-barricade.py`, 4 threads, under a minute).
- `code/find-refusals.py` lists the refusals; `code/count-cards.py` counts cards of the same shape.
- No phase AI arm: this traces one engine check, not playing strength.

## Decision rule
none set

## Results
- All 72 refusals have the engine reason `No legal targets available`. They fall on turns 21 to 26.
- At decision 454 (turn 21), the opponent controls Crystal Barricade: "You have hexproof." Midnight Snack's ability targets an opponent, so it has no legal target. The refusal is right; the offer is wrong.
- Control: in 267 probed decisions from the 3 other games where Snack was in play, the ability was offered 3 times, never with a Barricade out, and accepted all 3 times.
- Cause, from reading the code (`mtg/phase.nosync/crates/engine/src/game`):
  - The offer is judged by `activation_verdict` (`casting.rs`), which first tries a shortcut, `simple_legal_target_assignment_exists_for_ability`, ending in `has_legal_target_with_context` (`targeting.rs:813`).
  - "Target opponent" is stored as a typed filter with no card types and controller Opponent. The full target list (`find_legal_targets_with_context`, `targeting.rs:620`) knows this shape means players only.
  - The shortcut doesn't. It first loops over the battlefield, where "no card types" means "any permanent", so any permanent the opponent controls counts as a legal target.
  - Activating the ability uses the full list, finds only a hexproof player, and refuses.
- The shortcut came from upstream (d5f2f9690f, 2026-06-30, #4677), so this is an upstream bug, not one of ours.
- Reach: 70 cards in the card data have an activated ability with this target shape (counting top-level effects only). In the FDN, ORI and DSK draft pools it is only Midnight Snack. It needs an opponent who can't be targeted and who controls a permanent that can.

## Verdict
Found: a wrong offer, not a wrong rule. The refused move changes nothing in the game, and the room strikes it and asks the agent again. The cost is a dead option shown to the agent.

The earlier test missed it because it had no hexproof opponent. The cause is read from the code and fits the game and the control; no fix has been written or tested.

## Next
- Fix: in `has_legal_target_with_context`, when `filter.denotes_player_target()` holds, skip the battlefield loop and use the full list. Test: Midnight Snack against an opponent with Crystal Barricade must not be offered, and must be offered without it.
- Logged in `mtg/BUGS.md` as MTG-1.

## Sources
The play-check files above, `room probe` output, and the phase source at 14c2535128.
