# Brass: Birmingham engine

A rules engine for Brass: Birmingham at 2–4 players, built for self-play
search. It uses the same contract as the Wingspan engine (`node`,
`legal_steps`, `apply_step`, chance outcomes, `determinize`).

- **[RULES.md](RULES.md)** lists every rule with its rulebook page and the code and
  test for it. The **Rulings** section is the first place to look if a game
  looks wrong.
- `src/data.rs` holds the board, tiles, cards and merchants.
- `src/engine.rs` holds the rules.
- `src/invariants.rs` holds the state checks the fuzzer runs after every step.

## Checking the rules

Run the tests: 37 scenario tests plus random games checked against the invariants.

```bash
cargo test --release
```

Watch a whole random game, including resource sources, flips, income and era
scoring. The arguments are the seed, then the player count.

```bash
cargo run --release --bin watch -- 7 4
```

`watch` options:
- `--board` prints the full board every round.
- `--draws` shows card draws.
- `--uniform` picks steps uniformly at random.
- `--quiet` hides automatic events.

Play a game yourself. You take seat 0 and the other seats play randomly; `--all`
lets you choose every seat's moves. At the prompt, enter a step number, `b` for
the board or `q` to quit.

```bash
cargo run --release --bin play -- 7 3
```

Fuzz many games against the invariants and report how often each rule path came
up. Progress goes to `fuzz-progress.txt`. The first failure is written to
`fuzz-failure.txt` with the seed to replay.

```bash
cargo run --release --bin fuzz -- --games 20000 --players 4
```

To check the data against a physical set, follow [CHECKLIST.md](CHECKLIST.md). Its appendix is
the output of `cargo run --release --bin datasheet`.

## Model

- `GameState` is `Copy` and has no heap. Work still pending (resource sourcing,
  the second link, selling more tiles, income, shortfall) sits on a small frame
  stack, so every choice is a separate decision.
- A decision with only one legal step is applied automatically.
- Randomness consists of explicit chance nodes: merchant tiles, turn order and
  card draws. Hidden information is the other players' hands and the face-down
  discards. `determinize` resamples them for one observer.
