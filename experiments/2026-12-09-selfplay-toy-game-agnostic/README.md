---
id: 2026-12-09-selfplay-toy-game-agnostic
title: Toy game through the shared selfplay layer — is the framework really game-agnostic?
area: selfplay
kind: test
status: done
started: 2026-12-09 00:29
ended: 2026-12-09 00:52
machine: mac
asked_by: user
recorded: reconstructed (session transcript d34fba56 2026-12-09; commits afe7876, d17e2b8; selfplay/NEW_GAME.md)
related: [2026-12-05-selfplay-setups-research]
---

## Question
Is the new `selfplay/` layer free of Brass-specific code, so that another game (Tzolk'in, Wingspan) can train through it with minimal change? It was the first shared layer (Wingspan and Tzolk'in shared nothing). The user asked: "make sure to write this in such a way that it is reusable … a reusable layer, then the brass layer … between that and the engine". Then: "Survey the code and see if everything is reusable (e.g. if we wanted, we could run tzolkin under these parameters with minimal change, etc.)" (2026-12-09).

## Setup
- Code: a deliberately un-Brass-like toy game in `selfplay/toy/` (3 players, dice and a deck, no aux targets, no greedy bot, a different action space), with layer-contract tests `selfplay/toy/tests/contract.rs`: hidden information stays hidden, games replay exactly.
  - Committed with the framework: `afe7876` (2026-12-09, "selfplay: game-agnostic PPO self-play framework").
- Commands: `code/commands.sh` (copied from the transcript). PPO with 3 players, 40 iterations × 2000 games, net 64×2, then an arena on 300 deals against random.
- A second pass (00:46–00:52) added the two optional inputs, sparse card ids and per-option action features. The toy used both. It re-checked:
  - Rust/PyTorch parity;
  - that the new weights actually trained;
  - that Brass was unchanged: parity, the 8 layer tests, update time.
- Scale: minutes on a few threads, next to the overnight Brass pilot.

## Decision rule
None written down. The implied bar: the toy trains end to end with no change to `selfplay/` beyond generic fixes, and its net beats random.

## Results
- **Leaks found and fixed in the shared layer:**
  - a game with no aux targets crashed the shard reader and the model;
  - the trainer's default evaluation opponent was Brass's greedy bot (now named in each game's spec);
  - the launcher was a Brass script (now the generic `selfplay/tools/campaign.py` plus a JSON file);
  - seeded deck and dice helpers moved to the shared `selfplay/src/chance.rs`.
- **Toy learns:** +2.3 ± 0.35 points vs random after 40 iterations. With sparse ids and action features turned on: +2.2 ± 0.35.
- **Parity:**
  - Rust vs PyTorch within 4e-6 on every iteration with both new inputs on.
  - The new action head grew from 0 to a norm of 1.2, so the agreement isn't both sides computing zero.
  - Brass parity stayed at 9.5e-7.
  - Brass update time was about 4.2 s against 6.9 s for the pilot running alongside, so no slower.
- **Not verified:** on the toy, search at 32 sims (k = 4) did slightly worse than the raw policy, −0.66 ± 0.44 on 200 deals. The toy's value head is weak.
- **Fit estimates** (`selfplay/NEW_GAME.md`): Wingspan about 500–600 lines (needs a seeded dealer and sparse card ids); Tzolk'in about 600–700 lines (needs per-option features for "Take", a wrapper state, determinize).

## Verdict
Passed. The framework trains a second, structurally different game end to end, and the contract tests are the template for any new layer.
- Untested at the time: a game whose options are described *only* by features, as Tzolk'in's "Take" would be.
- MTG later became the second real layer (`mtg/ai`), using sparse ids and entity tables (`2c25b7d`).

## Next
- `selfplay/NEW_GAME.md` is the guide for adding a game. Every new layer should pass `toy/tests/contract.rs`-style tests.
- `2026-12-21-infra-selfplay-runner-speedups` re-ran the toy contract tests against the new runner (3 passed).
- Don't rebuild a separate trainer per game. Extend the shared spec with optional inputs instead.

## Sources
- Transcript `d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl`, 2026-12-09 05:02–05:52 UTC: the user's requests, the commands and the reported numbers (certain for the numbers quoted; the run folder was in a scratchpad and is gone).
- Commits `afe7876` (framework, toy, NEW_GAME.md), `2c25b7d` (entity tables, 2026-12-16).
- Times in front matter are local (UTC−5).
