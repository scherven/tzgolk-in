# W4: the game and the program, how it was checked

Paths at the top of `env.sh` are the scratch folders used that night; change them. Everything goes through `mtg/tools/slots.py`.

- `big.sh`: `aky-play check` replay, leaks, sound and reader over a few thousand games, in parts.
- `games.sh NAME A B GAMES SEED`, then `side.py NAME`: the same two players in both engines, side by side (`check games`), z of each number per game.
- `mut.sh`, `mutants.py COPY OUT [NAME...]`: plants one error at a time in a private copy of the tree; each must be caught by `check leaks`, `replay`, `sound`, `tests/game.rs` or `tests/layer.rs`. The copy: `git archive HEAD mtg/aky mtg/ai mtg/room mtg/Cargo.* mtg/built_from.rs mtg/puzzles selfplay | tar -x -C COPY`, the engine folders and `mtg/data` as links or clones.
- `parity.py SPEC STATE NET SHARDS ENTITIES`: the log-probabilities the Rust player wrote into shards against PyTorch on the same rows. ENTITIES is what `aky-play entities` writes; without it the net reads zeros and nothing agrees.
- The deck file is `aky-play decks mtg/data.nosync/human/fdn-decks.jsonl OUT` (136,969 of 137,444 decks), so that a deal is the same pair of decks in both programs.
- `chain2.sh`, `chain3.sh`, `last.sh`, `build.sh`, `tests.sh`: the order in which it all ran: old net and instruction counts; 20,000 games and planted errors; the last round on the final code.
